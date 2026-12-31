//! The Customize dialog's two tabs (Toolbars and Commands), drawn as one widget like the
//! common dialogs: a check-list of bands with New/Rename/Delete/Reset, and a categories /
//! commands list with images. Dragging a command onto the band strip (or Add/double-click)
//! queues it for the chosen band.

use crate::{
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent},
    paint::PaintCx,
    theme::Edge,
    theme::classic::frame_rect,
    widget::{
        Accessible, Base, EventCx, Notify, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::tool_band::{
        ToolBandCommand, ToolBandCustomizeModel, ToolBandCustomizeResult, ToolBandEntry,
    },
};

const ROW: i32 = 18;
const TAB_H: i32 = 22;
const CHECK: i32 = 13;

const OK_COMMAND: u64 = 0xFFFE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Tab(usize),
    Band(usize),
    BandCheck(usize),
    Category(usize),
    Command(usize),
    BandDrop(usize),
    Add,
    New,
    Rename,
    Delete,
    Reset,
    Ok,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    None,
    Command {
        index: usize,
        start: Point,
        moved: bool,
    },
    Rename,
}

struct Layout {
    tabs: [Rect; 2],
    band_list: Rect,
    categories: Rect,
    commands: Rect,
    band_strip: Rect,
    add: Rect,
    new: Rect,
    rename: Rect,
    delete: Rect,
    reset: Rect,
    ok: Rect,
    cancel: Rect,
}

impl Layout {
    fn new(size: Size, tab: usize) -> Self {
        let margin = 10;
        let tabs = [
            Rect::new(margin, 8, 78, TAB_H),
            Rect::new(margin + 80, 8, 78, TAB_H),
        ];
        let body = Rect::new(
            margin,
            8 + TAB_H,
            (size.width - margin * 2).max(100),
            (size.height - TAB_H - 8 - margin).max(120),
        );
        let footer = 26;
        let bottom = body.bottom() - footer;
        let list_h = (bottom - body.y - 10).max(80);
        let band_list = if tab == 0 {
            Rect::new(body.x + 4, body.y + 8, 190, list_h)
        } else {
            Rect::new(body.x + 4, body.y + 8, 0, 0)
        };
        let categories = if tab == 1 {
            Rect::new(body.x + 4, body.y + 8, 118, list_h)
        } else {
            Rect::new(0, 0, 0, 0)
        };
        let commands = if tab == 1 {
            Rect::new(body.x + 128, body.y + 8, body.width - 136, list_h - 54)
        } else {
            Rect::new(0, 0, 0, 0)
        };
        let band_strip = if tab == 1 {
            Rect::new(body.x + 4, body.y + 8 + list_h - 46, body.width - 8, 40)
        } else {
            Rect::new(0, 0, 0, 0)
        };
        let button_y = body.bottom() - footer + 2;
        let new = Rect::new(body.x + 4, button_y, 50, 22);
        let rename = Rect::new(new.right() + 6, button_y, 58, 22);
        let delete = Rect::new(rename.right() + 6, button_y, 52, 22);
        let reset = Rect::new(delete.right() + 6, button_y, 52, 22);
        let add = Rect::new(body.x + 4, button_y, 50, 22);
        let cancel = Rect::new(body.right() - 4 - 72, button_y, 72, 22);
        let ok = Rect::new(cancel.x - 78, button_y, 72, 22);
        Self {
            tabs,
            band_list,
            categories,
            commands,
            band_strip,
            add,
            new,
            rename,
            delete,
            reset,
            ok,
            cancel,
        }
    }
}

/// The modal Customize dialog's client widget (two tabs).
pub struct ToolBandCustomize<M> {
    base: Base,
    model: ToolBandCustomizeModel,
    original: ToolBandCustomizeModel,
    tab: usize,
    selected_band: Option<usize>,
    selected_category: usize,
    selected_command: Option<usize>,
    editing: Option<String>,
    additions: Vec<(String, String)>,
    deleted: Vec<String>,
    reset: bool,
    pressed: Option<Hit>,
    hot: Option<Hit>,
    drag: Drag,
    strings: crate::strings::CustomizeStrings,
    on_ok: Option<Box<dyn Fn(ToolBandCustomizeResult) -> M>>,
}

impl<M> std::fmt::Debug for ToolBandCustomize<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolBandCustomize")
            .field("tab", &self.tab)
            .field("bands", &self.model.bands.len())
            .finish_non_exhaustive()
    }
}

impl<M: 'static> ToolBandCustomize<M> {
    /// The Customize dialog for `model` (a host's current bands and commands).
    pub fn new(model: ToolBandCustomizeModel) -> Self {
        let original = model.clone();
        Self {
            base: Base::with_size(450, 320),
            model,
            original,
            tab: 0,
            selected_band: None,
            selected_category: 0,
            selected_command: None,
            editing: None,
            additions: Vec::new(),
            deleted: Vec::new(),
            reset: false,
            pressed: None,
            hot: None,
            drag: Drag::None,
            strings: crate::strings::CustomizeStrings::default(),
            on_ok: None,
        }
    }

    common_widget_methods!();

    /// Sends `message(result)` when OK is pressed.
    pub fn on_ok(mut self, message: impl Fn(ToolBandCustomizeResult) -> M + 'static) -> Self {
        self.on_ok = Some(Box::new(message));
        self
    }

    /// The visible tab: 0 for Toolbars, 1 for Commands.
    pub fn selected_index(&self) -> usize {
        self.tab
    }

    /// Shows the Toolbars (0) or Commands (1) tab.
    pub fn set_selected_index(&mut self, tab: usize) {
        self.tab = tab.min(1);
        if self.tab == 0 {
            self.selected_band.get_or_insert(0);
        }
    }

    /// The host model the dialog edits.
    pub fn model(&self) -> &ToolBandCustomizeModel {
        &self.model
    }

    /// The edits OK would apply.
    pub fn result(&self) -> ToolBandCustomizeResult {
        ToolBandCustomizeResult {
            bands: self.model.bands.clone(),
            additions: self.additions.clone(),
            deleted: self.deleted.clone(),
            reset: self.reset,
        }
    }

    /// Shows or hides the band at `index`.
    pub fn toggle_band(&mut self, index: usize) {
        if let Some(band) = self.model.bands.get_mut(index) {
            band.visible = !band.visible;
        }
    }

    /// Selects the band at `index`.
    pub fn set_selected_band(&mut self, index: usize) {
        if index < self.model.bands.len() {
            self.selected_band = Some(index);
        }
    }

    /// Selects the command category at `index`.
    pub fn set_selected_category(&mut self, index: usize) {
        self.selected_category = index;
        self.selected_command = None;
    }

    /// Selects the command at `index` in the category.
    pub fn set_selected_command(&mut self, index: usize) {
        if self.commands().get(index).is_some() {
            self.selected_command = Some(index);
        }
    }

    /// Adds the selected command to the selected band (or the first one).
    pub fn add_selected_command(&mut self) -> bool {
        let command = self
            .commands()
            .get(self.selected_command.unwrap_or(usize::MAX))
            .map(|command| command.id.clone());
        let Some(command) = command else {
            return false;
        };
        let Some(band) = self
            .selected_band
            .and_then(|index| self.model.bands.get(index))
            .or_else(|| self.model.bands.first())
            .map(|band| band.id.clone())
        else {
            return false;
        };
        self.add_command_to(&band, &command);
        true
    }

    /// Adds `command` to `band`'s end when OK applies the result.
    pub fn add_command_to(&mut self, band: &str, command: &str) {
        self.additions.push((band.to_owned(), command.to_owned()));
    }

    /// Starts renaming the selected band.
    pub fn edit_selected_band(&mut self) {
        if let Some(index) = self.selected_band
            && let Some(band) = self.model.bands.get_mut(index)
        {
            self.editing = Some(band.caption.clone());
            self.drag = Drag::Rename;
        }
    }

    fn commands(&self) -> Vec<&ToolBandCommand> {
        let category = self.categories().get(self.selected_category).cloned();
        self.model
            .commands
            .iter()
            .filter(|command| {
                category
                    .as_ref()
                    .is_none_or(|category| &command.category == category)
            })
            .collect()
    }

    fn categories(&self) -> Vec<String> {
        let mut categories = Vec::new();
        for command in &self.model.commands {
            if !categories.contains(&command.category) {
                categories.push(command.category.clone());
            }
        }
        categories
    }

    fn layout(&self) -> Layout {
        Layout::new(self.base.size(), self.tab)
    }

    fn hit(&self, point: Point) -> Option<Hit> {
        let layout = self.layout();
        for (index, tab) in layout.tabs.iter().enumerate() {
            if tab.contains(point) {
                return Some(Hit::Tab(index));
            }
        }
        for (index, rect) in [
            (Hit::New, layout.new),
            (Hit::Rename, layout.rename),
            (Hit::Delete, layout.delete),
            (Hit::Reset, layout.reset),
            (Hit::Add, layout.add),
            (Hit::Ok, layout.ok),
            (Hit::Cancel, layout.cancel),
        ] {
            if rect.contains(point) {
                return Some(index);
            }
        }
        if self.tab == 0 && layout.band_list.contains(point) {
            let row = ((point.y - layout.band_list.y) / ROW).max(0) as usize;
            if row < self.model.bands.len() {
                let check = Rect::new(
                    layout.band_list.x + 3,
                    layout.band_list.y + row as i32 * ROW + 3,
                    CHECK,
                    CHECK,
                );
                if check.contains(point) {
                    return Some(Hit::BandCheck(row));
                }
                return Some(Hit::Band(row));
            }
        }
        if self.tab == 1 {
            if layout.categories.contains(point) {
                let row = ((point.y - layout.categories.y) / ROW).max(0) as usize;
                if row < self.categories().len() {
                    return Some(Hit::Category(row));
                }
            }
            if layout.commands.contains(point) {
                let row = ((point.y - layout.commands.y) / ROW).max(0) as usize;
                if row < self.commands().len() {
                    return Some(Hit::Command(row));
                }
            }
            if layout.band_strip.contains(point) {
                let column = ((point.x - layout.band_strip.x - 2).max(0) / 72) as usize;
                if column < self.model.bands.len() {
                    return Some(Hit::BandDrop(column));
                }
            }
        }
        None
    }

    fn activate(&mut self, hit: Hit, cx: &mut EventCx<'_, M>) {
        match hit {
            Hit::Tab(tab) => self.set_selected_index(tab),
            Hit::Band(index) => {
                self.selected_band = Some(index);
            }
            Hit::BandCheck(index) => {
                self.selected_band = Some(index);
                self.toggle_band(index);
            }
            Hit::Category(index) => self.set_selected_category(index),
            Hit::Command(index) => {
                self.selected_command = Some(index);
            }
            Hit::BandDrop(index) => {
                self.selected_band = Some(index);
                if let Some(command) = self.selected_command
                    && let Some(command) = self.commands().get(command)
                    && let Some(band) = self.model.bands.get(index)
                {
                    let (band, command) = (band.id.clone(), command.id.clone());
                    self.add_command_to(&band, &command);
                }
            }
            Hit::Add => {
                self.add_selected_command();
            }
            Hit::New => {
                let template = cx.strings.customize.custom_band.as_ref();
                let mut n = self.model.bands.len() + 1;
                let mut title = crate::strings::fill_template(template, n);
                while self.model.bands.iter().any(|band| band.caption == title) {
                    n += 1;
                    title = crate::strings::fill_template(template, n);
                }
                self.model.bands.push(ToolBandEntry {
                    id: format!("band-{n}"),
                    caption: title,
                    row: 0,
                    offset: 0,
                    visible: true,
                    floating: None,
                    buttons: Vec::new(),
                });
                self.selected_band = Some(self.model.bands.len() - 1);
            }
            Hit::Rename => self.edit_selected_band(),
            Hit::Delete => {
                if let Some(index) = self.selected_band
                    && index < self.model.bands.len()
                {
                    let band = self.model.bands.remove(index);
                    self.deleted.push(band.id);
                    self.selected_band = self
                        .model
                        .bands
                        .get(index.min(self.model.bands.len().saturating_sub(1)))
                        .map(|_| index.min(self.model.bands.len() - 1));
                }
            }
            Hit::Reset => {
                self.model = self.original.clone();
                self.additions.clear();
                self.deleted.clear();
                self.reset = true;
                self.selected_band = self.model.bands.first().map(|_| 0);
            }
            Hit::Ok => {
                let result = self.result();
                if let Some(message) = &self.on_ok {
                    cx.emit(message(result));
                }
                cx.notify = Some(Notify::ModalResult(crate::ModalResult::Ok));
            }
            Hit::Cancel => {
                cx.notify = Some(Notify::ModalResult(crate::ModalResult::Cancel));
            }
        }
        cx.request_redraw();
    }

    fn paint_button(&self, cx: &mut PaintCx<'_>, rect: Rect, caption: &str, pressed: bool) {
        let s = cx.scheme;
        let face = s.button_face;
        cx.list().fill_rect(rect, face);
        crate::frame::paint_button_edge(cx.list(), rect, pressed, s);
        let text = cx.measure(caption, cx.ui_style());
        cx.text(
            Point::new(
                rect.x + (rect.width - text.width) / 2 + i32::from(pressed),
                rect.y + (rect.height - text.height) / 2 + i32::from(pressed),
            ),
            caption,
            s.button_text,
            cx.ui_style(),
            None,
        );
    }

    fn paint_list(&self, cx: &mut PaintCx<'_>, rect: Rect, rows: usize) {
        if rect.width <= 0 || rect.height <= 0 {
            return;
        }
        let s = cx.scheme;
        cx.list().fill_rect(rect, s.window);
        cx.edge(rect, Edge::SunkenThin);
        let rows = rows.min(((rect.height - 2) / ROW).max(0) as usize);
        let _ = rows;
    }
}

impl<M: 'static> Default for ToolBandCustomize<M> {
    fn default() -> Self {
        Self::new(ToolBandCustomizeModel {
            bands: Vec::new(),
            commands: Vec::new(),
            images: None,
        })
    }
}

impl<M: 'static> WidgetImpl<M> for ToolBandCustomize<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn localize(&mut self, strings: &crate::strings::Strings, _locale: &crate::strings::Locale) {
        if self.strings != strings.customize {
            self.strings = strings.customize.clone();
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
        cx.list().fill_rect(rect, s.button_face);
        let strings = &self.strings;
        let layout = self.layout().translate(rect.origin());
        for (index, tab) in layout.tabs.iter().enumerate() {
            let selected = index == self.tab;
            let face = if selected { s.window } else { s.button_face };
            cx.list().fill_rect(*tab, face);
            cx.edge(
                *tab,
                if selected {
                    Edge::RaisedThin
                } else {
                    Edge::Raised
                },
            );
            let strings = &self.strings;
            let caption = if index == 0 {
                strings.toolbars.as_ref()
            } else {
                strings.commands.as_ref()
            };
            let text = cx.measure(caption, cx.ui_style());
            cx.text(
                Point::new(
                    tab.x + (tab.width - text.width) / 2,
                    tab.y + (tab.height - text.height) / 2,
                ),
                caption,
                s.button_text,
                cx.ui_style(),
                None,
            );
        }
        let body = Rect::new(
            layout.tabs[0].x,
            layout.tabs[0].bottom(),
            layout.band_strip.width.max(layout.commands.width).max(300),
            0,
        );
        let _ = body;
        if self.tab == 0 {
            self.paint_list(cx, layout.band_list, self.model.bands.len());
            for (index, band) in self.model.bands.iter().enumerate() {
                let y = layout.band_list.y + 1 + index as i32 * ROW;
                if y + ROW > layout.band_list.bottom() {
                    break;
                }
                if self.selected_band == Some(index) {
                    cx.list().fill_rect(
                        Rect::new(layout.band_list.x + 1, y, layout.band_list.width - 2, ROW),
                        s.highlight,
                    );
                }
                let check = Rect::new(layout.band_list.x + 3, y + 2, CHECK, CHECK);
                cx.list().fill_rect(check, s.window);
                cx.edge(check, Edge::SunkenThin);
                if band.visible {
                    let mark = s.window_text;
                    for (dx, dy) in [(3, 5), (4, 6), (5, 7), (6, 8), (7, 7), (8, 6), (9, 5)] {
                        cx.list()
                            .fill_rect(Rect::new(check.x + dx, check.y + dy, 1, 1), mark);
                    }
                }
                let color = if band.visible {
                    s.window_text
                } else {
                    s.gray_text
                };
                let origin = Point::new(check.right() + 5, y + 3);
                let caption = if self.editing.is_some()
                    && self.selected_band == Some(index)
                    && let Some(text) = &self.editing
                {
                    text.as_str()
                } else {
                    band.caption.as_str()
                };
                cx.text(origin, caption, color, cx.ui_style(), None);
            }
            let strings = &self.strings;
            self.paint_button(
                cx,
                layout.new,
                strings.new.as_ref(),
                self.pressed == Some(Hit::New),
            );
            self.paint_button(
                cx,
                layout.rename,
                strings.rename.as_ref(),
                self.pressed == Some(Hit::Rename),
            );
            self.paint_button(
                cx,
                layout.delete,
                strings.delete.as_ref(),
                self.pressed == Some(Hit::Delete),
            );
            self.paint_button(
                cx,
                layout.reset,
                strings.reset.as_ref(),
                self.pressed == Some(Hit::Reset),
            );
        } else {
            self.paint_list(cx, layout.categories, self.categories().len());
            for (index, category) in self.categories().iter().enumerate() {
                let y = layout.categories.y + 1 + index as i32 * ROW;
                if y + ROW > layout.categories.bottom() {
                    break;
                }
                if index == self.selected_category {
                    cx.list().fill_rect(
                        Rect::new(layout.categories.x + 1, y, layout.categories.width - 2, ROW),
                        s.highlight,
                    );
                }
                cx.text(
                    Point::new(layout.categories.x + 5, y + 3),
                    category,
                    s.window_text,
                    cx.ui_style(),
                    None,
                );
            }
            self.paint_list(cx, layout.commands, self.commands().len());
            for (index, command) in self.commands().iter().enumerate() {
                let y = layout.commands.y + 1 + index as i32 * ROW;
                if y + ROW > layout.commands.bottom() {
                    break;
                }
                if self.selected_command == Some(index) {
                    cx.list().fill_rect(
                        Rect::new(layout.commands.x + 1, y, layout.commands.width - 2, ROW),
                        s.highlight,
                    );
                }
                if let Some(image) = command
                    .image
                    .and_then(|index| self.model.images.as_ref()?.get(index))
                {
                    cx.image(Rect::new(layout.commands.x + 4, y + 1, 16, 16), image);
                }
                cx.text(
                    Point::new(layout.commands.x + 24, y + 3),
                    &command.caption,
                    s.window_text,
                    cx.ui_style(),
                    None,
                );
            }
            self.paint_list(cx, layout.band_strip, self.model.bands.len());
            for (index, band) in self.model.bands.iter().enumerate() {
                let cell = Rect::new(
                    layout.band_strip.x + 2 + index as i32 * 72,
                    layout.band_strip.y + 2,
                    70,
                    16,
                );
                if cell.right() > layout.band_strip.right() {
                    break;
                }
                cx.list().fill_rect(cell, s.button_face);
                frame_rect(cx.list(), cell, s.button_shadow);
                let text = cx.measure(&band.caption, cx.ui_style());
                cx.text(
                    Point::new(
                        cell.x + (cell.width - text.width).max(0) / 2,
                        cell.y + (cell.height - text.height) / 2,
                    ),
                    &band.caption,
                    s.button_text,
                    cx.ui_style(),
                    None,
                );
            }
            self.paint_button(
                cx,
                layout.add,
                strings.add.as_ref(),
                self.pressed == Some(Hit::Add),
            );
        }
        let strings = &self.strings;
        self.paint_button(
            cx,
            layout.ok,
            strings.ok.as_ref(),
            self.pressed == Some(Hit::Ok),
        );
        self.paint_button(
            cx,
            layout.cancel,
            strings.cancel.as_ref(),
            self.pressed == Some(Hit::Cancel),
        );
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if event.button != crate::input::MouseButton::Left {
            return;
        }
        let hit = if event.inside {
            self.hit(event.position)
        } else {
            None
        };
        if hit != self.hot {
            self.hot = hit;
            cx.request_redraw();
        }
        match event.kind {
            PointerKind::Down => {
                self.pressed = hit;
                if let Some(Hit::Command(index)) = hit {
                    self.drag = Drag::Command {
                        index,
                        start: event.position,
                        moved: false,
                    };
                }
            }
            PointerKind::Up => {
                if let Drag::Command {
                    index,
                    start,
                    moved,
                } = self.drag
                {
                    self.drag = Drag::None;
                    if moved {
                        if let Some(Hit::BandDrop(band)) = hit {
                            self.selected_command = Some(index);
                            self.selected_band = Some(band);
                            if let Some(command) = self.commands().get(index)
                                && let Some(entry) = self.model.bands.get(band)
                            {
                                let (band, command) = (entry.id.clone(), command.id.clone());
                                self.add_command_to(&band, &command);
                            }
                            cx.request_redraw();
                            return;
                        }
                    } else if start == event.position {
                        // A click selects the command; a double click adds it.
                        if event.clicks >= 2 && hit == Some(Hit::Command(index)) {
                            self.selected_command = Some(index);
                            self.add_selected_command();
                            cx.request_redraw();
                            return;
                        }
                    }
                }
                if let Some(pressed) = self.pressed.take()
                    && Some(pressed) == hit
                {
                    self.activate(pressed, cx);
                }
            }
            PointerKind::Move => {
                if let Drag::Command { start, moved, .. } = self.drag
                    && !moved
                    && ((event.position.x - start.x).abs() > 3
                        || (event.position.y - start.y).abs() > 3)
                {
                    self.drag = match self.drag {
                        Drag::Command { index, start, .. } => Drag::Command {
                            index,
                            start,
                            moved: true,
                        },
                        other => other,
                    };
                    cx.request_redraw();
                }
            }
            PointerKind::Enter | PointerKind::Leave => {}
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        if let Some(text) = &mut self.editing {
            match event.key {
                Key::Backspace => {
                    text.pop();
                    cx.request_redraw();
                    true
                }
                Key::Escape => {
                    self.editing = None;
                    if self.drag == Drag::Rename {
                        self.drag = Drag::None;
                    }
                    cx.request_redraw();
                    true
                }
                Key::Enter => {
                    if let Some(index) = self.selected_band
                        && let Some(band) = self.model.bands.get_mut(index)
                    {
                        let title = self.editing.take().unwrap_or_default();
                        if !title.trim().is_empty() {
                            band.caption = title;
                        }
                    }
                    self.drag = Drag::None;
                    cx.request_redraw();
                    true
                }
                _ => false,
            }
        } else {
            match event.key {
                Key::Tab => {
                    self.set_selected_index(1 - self.tab);
                    cx.request_redraw();
                    true
                }
                Key::Escape => {
                    cx.notify = Some(Notify::ModalResult(crate::ModalResult::Cancel));
                    true
                }
                Key::Enter => {
                    let result = self.result();
                    if let Some(message) = &self.on_ok {
                        cx.emit(message(result));
                    }
                    cx.notify = Some(Notify::ModalResult(crate::ModalResult::Ok));
                    true
                }
                _ => false,
            }
        }
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if let Some(edit) = &mut self.editing {
            edit.push_str(text);
            cx.request_redraw();
        }
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        if command == OK_COMMAND {
            let result = self.result();
            if let Some(message) = &self.on_ok {
                cx.emit(message(result));
            }
            cx.notify = Some(Notify::ModalResult(crate::ModalResult::Ok));
        }
    }
}

impl<M: 'static> Widget<M> for ToolBandCustomize<M> {}

impl Layout {
    fn translate(self, origin: Point) -> Self {
        let shift = |rect: Rect| rect.translate(origin);
        Self {
            tabs: [shift(self.tabs[0]), shift(self.tabs[1])],
            band_list: shift(self.band_list),
            categories: shift(self.categories),
            commands: shift(self.commands),
            band_strip: shift(self.band_strip),
            add: shift(self.add),
            new: shift(self.new),
            rename: shift(self.rename),
            delete: shift(self.delete),
            reset: shift(self.reset),
            ok: shift(self.ok),
            cancel: shift(self.cancel),
        }
    }
}
