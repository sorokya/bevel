//! Toolbar bands: the 2001–2002 command-bar host (VS.NET 2002's `CommandBar`, Office XP's
//! toolbar container and VCL's `TControlBar`/`TCoolBar`).
//!
//! A [`ToolBand`] holds ordinary [`ToolBar`](crate::ToolBar)s as bands. Each band can be
//! dragged by its gripper along a row or into another row, floated in the dock system's
//! small-caption tool window, hidden, and customized. A band that is narrower than its
//! buttons draws the overflow chevron; its popup lists the hidden buttons and an Add or
//! Remove Buttons check-list. The layout is a stable RON [`ToolBandLayout`] like
//! [`DockLayout`](crate::DockLayout).

use std::{collections::BTreeMap, rc::Rc};

use serde::{Deserialize, Serialize};

use crate::{
    command_bar::flat_colors,
    geometry::{Point, Rect, Size},
    image::ImageList,
    menu::{Menu, MenuItem},
    paint::PaintCx,
    theme::ThemeMetrics,
    widget::{
        Accessible, Align, Base, ChildPlacement, Container, EventCx, Notify, PointerEvent,
        PointerKind, Role, Widget, WidgetId, common_widget_methods, sealed::WidgetImpl,
    },
    widgets::ToolButton,
    widgets::toolbar::{BandSpec, CUSTOMIZE_COMMAND},
};

/// A drag the user started on a band's gripper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandDragPhase {
    /// The drag began.
    Start,
    /// The pointer moved during the drag.
    Move,
    /// The drag ended (the drop).
    End,
}

/// What a band's toolbar tells its [`ToolBand`] host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandEvent {
    /// The gripper is dragged (the point is toolbar-relative).
    Drag {
        /// Where the drag is.
        phase: BandDragPhase,
        /// The pointer, in the band's coordinates.
        point: Point,
        /// The click count of the press that started it.
        clicks: u8,
    },
    /// The gripper was double-clicked: float or dock the band.
    DoubleClick,
    /// The user right-clicked the band.
    ContextMenu {
        /// Where the click was, in the band's coordinates.
        point: Point,
    },
    /// The overflow menu's Add or Remove Buttons changed a button.
    ButtonVisibility {
        /// The button's index in the band.
        index: usize,
        /// Whether it should show.
        visible: bool,
    },
    /// The overflow or context menu chose Customize...
    Customize,
}

/// One button the Customize dialog can add, with the app's shared menu image index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolBandCommand {
    /// The command's stable id.
    pub id: String,
    /// The caption the Customize dialog shows.
    pub caption: String,
    /// The category it appears under.
    pub category: String,
    /// The index of its image in the shared image list.
    pub image: Option<usize>,
}

impl ToolBandCommand {
    /// A command named `caption` in `category`, with the stable `id`.
    pub fn new(
        id: impl Into<String>,
        caption: impl Into<String>,
        category: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            caption: caption.into(),
            category: category.into(),
            image: None,
        }
    }

    /// Sets the command's image index in the shared image list.
    pub fn image(mut self, index: usize) -> Self {
        self.image = Some(index);
        self
    }
}

/// One band in a saved [`ToolBandLayout`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolBandEntry {
    /// The band's stable id.
    pub id: String,
    /// The band's caption.
    #[serde(rename = "title")]
    pub caption: String,
    /// The row it sits in (0 is the first).
    pub row: u32,
    /// Its x offset within the row.
    pub offset: i32,
    /// Whether it is shown.
    pub visible: bool,
    /// The tool window's outer rectangle, in the host's client coordinates.
    #[serde(default)]
    pub floating: Option<crate::DockRect>,
    /// The explicit visibility of every button (separators are not listed).
    #[serde(default)]
    pub buttons: Vec<bool>,
}

impl ToolBandEntry {
    /// Whether the band is shown and docked.
    pub fn visible(&self) -> bool {
        self.visible && self.floating.is_none()
    }
}

/// A stable, serializable snapshot of a band host's arrangement.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolBandLayout {
    /// The bands, in host order.
    pub bands: Vec<ToolBandEntry>,
}

impl ToolBandLayout {
    /// Writes the layout as pretty RON.
    pub fn save(&self) -> String {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new())
            .expect("a tool band layout always serializes")
    }

    /// Reads a layout written by [`save`](Self::save). Errors name the problem.
    pub fn load(text: &str) -> Result<Self, crate::Error> {
        ron::from_str(text).map_err(|error| {
            crate::Error::new(
                crate::ErrorKind::Layout,
                format!("tool band layout: {error}"),
            )
        })
    }

    /// The saved entry for band `id`.
    pub fn band(&self, id: &str) -> Option<&ToolBandEntry> {
        self.bands.iter().find(|band| band.id == id)
    }
}

/// The bands and commands the Customize dialog edits.
#[derive(Debug, Clone)]
pub struct ToolBandCustomizeModel {
    /// The bands to list.
    pub bands: Vec<ToolBandEntry>,
    /// The commands the user can add.
    pub commands: Vec<ToolBandCommand>,
    /// The images the commands and bands show.
    pub images: Option<ImageList>,
}

/// What the Customize dialog returns. The app applies it with
/// [`Ui::apply_tool_band_customization`](crate::Ui::apply_tool_band_customization).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ToolBandCustomizeResult {
    /// The bands with their edited titles and visibility.
    pub bands: Vec<ToolBandEntry>,
    /// `(band id, command id)` pairs, in the order the user added them.
    pub additions: Vec<(String, String)>,
    /// The ids of bands the user deleted.
    pub deleted: Vec<String>,
    /// Whether the user asked to restore the default arrangement.
    pub reset: bool,
}

struct BandState {
    id: WidgetId,
    band_id: String,
    title: String,
    row: u32,
    offset: i32,
    visible: bool,
    floating: Option<Rect>,
    buttons: Vec<bool>,
    button_slots: Vec<usize>,
    flat: bool,
    button_height: i32,
    captions: bool,
    order: usize,
    rect: Rect,
}

struct RowInfo {
    y: i32,
    height: i32,
}

#[derive(Debug, Clone, Copy)]
struct DragState {
    band: WidgetId,
    moved: bool,
}

pub(crate) enum ToolBandAction {
    Float { band: WidgetId, rect: Rect },
    Redock { band: WidgetId },
}

struct CommandSpec<M> {
    spec: ToolBandCommand,
    make: Rc<dyn Fn() -> ToolButton<M>>,
}

/// The top-edge host for several toolbars as draggable bands (VCL's `TControlBar`).
pub struct ToolBand<M> {
    base: Base,
    bands: Vec<BandState>,
    rows: Vec<RowInfo>,
    commands: Vec<CommandSpec<M>>,
    images: Option<ImageList>,
    actions: Vec<ToolBandAction>,
    /// The arrangement when the host first laid out (View → Reset Layout).
    initial: Option<ToolBandLayout>,
    drag: Option<DragState>,
    preview: Option<(i32, i32)>,
    on_layout_change: Option<Box<dyn Fn() -> M>>,
    on_customize: Option<Box<dyn Fn() -> M>>,
}

impl<M> std::fmt::Debug for ToolBand<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolBand")
            .field("bands", &self.bands.len())
            .field("rows", &self.rows.len())
            .finish_non_exhaustive()
    }
}

impl<M: 'static> ToolBand<M> {
    /// An empty band host, auto-sized and aligned to the top.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{ToolBand, ToolBar, ToolButton, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let bands = ui.form().add(ToolBand::new());
    /// ui.form().add_to(
    ///     bands,
    ///     ToolBar::new().band("standard", "Standard").button(ToolButton::new("&Open")),
    /// );
    /// # }
    /// ```
    pub fn new() -> Self {
        let mut base = Base::with_size(400, 29);
        base.align = Align::Top;
        base.auto_size = true;
        Self {
            base,
            bands: Vec::new(),
            rows: Vec::new(),
            commands: Vec::new(),
            images: None,
            actions: Vec::new(),
            initial: None,
            drag: None,
            preview: None,
            on_layout_change: None,
            on_customize: None,
        }
    }

    common_widget_methods!();

    /// Sends `message` after a user drags, shows, hides, floats or re-docks a band, or
    /// toggles a button. Programmatic setters stay silent.
    pub fn on_layout_change(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_layout_change = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes after a user changes the band layout.
    pub fn on_layout_change_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_layout_change = Some(Box::new(message));
        self
    }

    /// Sends `message` when the user chooses Customize... in a band's menu.
    pub fn on_customize(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_customize = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when the user chooses Customize....
    pub fn on_customize_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_customize = Some(Box::new(message));
        self
    }

    /// Adds a command the Customize dialog can put on a band. `make` builds the actual
    /// button; it runs when the user adds the command.
    pub fn command(
        mut self,
        spec: ToolBandCommand,
        make: impl Fn() -> ToolButton<M> + 'static,
    ) -> Self {
        self.commands.push(CommandSpec {
            spec,
            make: Rc::new(make),
        });
        self
    }

    /// The images new bands and command buttons use.
    pub fn images(mut self, images: ImageList) -> Self {
        self.images = Some(images);
        self
    }

    pub(crate) fn image_list(&self) -> Option<ImageList> {
        self.images.clone()
    }

    pub(crate) fn command_specs(&self) -> Vec<ToolBandCommand> {
        self.commands.iter().map(|c| c.spec.clone()).collect()
    }

    pub(crate) fn command_button(&self, id: &str) -> Option<ToolButton<M>> {
        self.commands
            .iter()
            .find(|command| command.spec.id == id)
            .map(|command| (command.make)())
    }

    /// The ids of the host's bands.
    pub fn band_ids(&self) -> Vec<&str> {
        self.bands
            .iter()
            .map(|band| band.band_id.as_str())
            .collect()
    }

    pub(crate) fn owns_band(&self, id: WidgetId) -> bool {
        self.bands.iter().any(|band| band.id == id)
    }

    /// The toolbar widget behind band `id`.
    pub fn band_widget(&self, id: &str) -> Option<WidgetId> {
        self.bands
            .iter()
            .find(|band| band.band_id == id)
            .map(|band| band.id)
    }

    /// Whether band `id` is shown, if it exists.
    pub fn is_band_visible(&self, id: &str) -> Option<bool> {
        self.bands
            .iter()
            .find(|band| band.band_id == id)
            .map(|band| band.visible)
    }

    /// Whether band `id` is in a floating tool window.
    pub fn is_band_floating(&self, id: &str) -> Option<bool> {
        self.bands
            .iter()
            .find(|band| band.band_id == id)
            .map(|band| band.floating.is_some())
    }

    /// Band `id`'s caption.
    pub fn band_caption(&self, id: &str) -> Option<&str> {
        self.bands
            .iter()
            .find(|band| band.band_id == id)
            .map(|band| band.title.as_str())
    }

    /// The band's rectangle in host coordinates.
    pub fn band_rect(&self, id: &str) -> Option<Rect> {
        self.bands
            .iter()
            .find(|band| band.band_id == id && band.floating.is_none() && band.visible)
            .map(|band| band.rect)
    }

    /// The number of rows with visible docked bands.
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Shows or hides a band without sending a message.
    pub fn set_band_visible(&mut self, id: &str, visible: bool) {
        if let Some(band) = self.bands.iter_mut().find(|band| band.band_id == id) {
            band.visible = visible;
        }
    }

    /// Renames band `id`, silently.
    pub fn set_band_caption(&mut self, id: &str, caption: impl Into<String>) {
        if let Some(band) = self.bands.iter_mut().find(|band| band.band_id == id) {
            band.title = caption.into();
        }
    }

    /// Shows or hides one of a band's buttons without sending a message. Changes the actual
    /// toolbar too when the host knows it.
    pub fn set_button_visible(&mut self, id: &str, index: usize, visible: bool) {
        if let Some(band) = self.bands.iter_mut().find(|band| band.band_id == id)
            && let Some(slot) = band.button_slots.iter().position(|slot| *slot == index)
            && let Some(button) = band.buttons.get_mut(slot)
        {
            *button = visible;
        }
    }

    /// Whether button `index` of band `id` is set to show.
    pub fn is_button_visible(&self, id: &str, index: usize) -> Option<bool> {
        self.bands
            .iter()
            .find(|band| band.band_id == id)
            .and_then(|band| {
                let slot = band.button_slots.iter().position(|slot| *slot == index)?;
                band.buttons.get(slot).copied()
            })
    }

    pub(crate) fn button_slots(&self, id: &str) -> Vec<usize> {
        self.bands
            .iter()
            .find(|band| band.band_id == id)
            .map(|band| band.button_slots.clone())
            .unwrap_or_default()
    }

    pub(crate) fn register_band(&mut self, id: WidgetId, spec: BandSpec) {
        if self.bands.iter().any(|band| band.id == id) {
            return;
        }
        let row = spec.row.unwrap_or_else(|| {
            self.bands
                .iter()
                .filter(|band| band.visible)
                .map(|band| band.row + 1)
                .max()
                .unwrap_or(0)
        });
        let order = self.bands.len();
        self.bands.push(BandState {
            id,
            band_id: spec.id,
            title: spec.caption,
            row,
            offset: spec.offset.unwrap_or(0),
            visible: spec.visible,
            floating: None,
            buttons: spec.buttons,
            button_slots: spec.button_slots,
            flat: spec.flat,
            button_height: spec.button_height,
            captions: spec.captions,
            order,
            rect: Rect::default(),
        });
    }

    pub(crate) fn unregister_band(&mut self, id: WidgetId) {
        self.bands.retain(|band| band.id != id);
    }

    pub(crate) fn push_button(&mut self, id: &str, slot: usize, visible: bool) {
        if let Some(band) = self.bands.iter_mut().find(|band| band.band_id == id) {
            band.buttons.push(visible);
            band.button_slots.push(slot);
        }
    }

    pub(crate) fn take_actions(&mut self) -> Vec<ToolBandAction> {
        std::mem::take(&mut self.actions)
    }

    /// The current arrangement.
    pub fn layout(&self) -> ToolBandLayout {
        ToolBandLayout {
            bands: self
                .bands
                .iter()
                .map(|band| ToolBandEntry {
                    id: band.band_id.clone(),
                    caption: band.title.clone(),
                    row: band.row,
                    offset: band.offset,
                    visible: band.visible,
                    floating: band.floating.map(crate::DockRect::from),
                    buttons: band.buttons.clone(),
                })
                .collect(),
        }
    }

    /// The bands, commands and images a Customize dialog edits.
    pub fn customize_model(&self) -> ToolBandCustomizeModel {
        ToolBandCustomizeModel {
            bands: self.layout().bands,
            commands: self.command_specs(),
            images: self.image_list(),
        }
    }

    /// Applies a saved arrangement silently. Floating bands are moved to tool windows and
    /// docked bands back, once the UI processes the queued actions. Returns whether
    /// anything changed.
    pub fn apply_layout(&mut self, layout: &ToolBandLayout) -> bool {
        let before = self.layout();
        for entry in &layout.bands {
            let Some(band) = self.bands.iter_mut().find(|band| band.band_id == entry.id) else {
                continue;
            };
            band.title.clone_from(&entry.caption);
            band.row = entry.row;
            band.offset = entry.offset;
            band.visible = entry.visible;
            band.buttons.clone_from(&entry.buttons);
            let floating = entry.floating.map(Rect::from);
            if floating != band.floating {
                match floating {
                    Some(rect) => {
                        band.floating = Some(rect);
                        self.actions.push(ToolBandAction::Float {
                            band: band.id,
                            rect,
                        });
                    }
                    None => {
                        if band.floating.take().is_some() {
                            self.actions.push(ToolBandAction::Redock { band: band.id });
                        }
                    }
                }
            }
        }
        self.layout() != before
    }

    /// Restores the arrangement at the first layout. Silent, but floating bands return to
    /// their rows asynchronously. Returns whether anything changed.
    pub fn reset_layout(&mut self) -> bool {
        let layout = self.initial.clone().unwrap_or_else(|| self.layout());
        let mut reset = layout;
        for band in &mut reset.bands {
            band.floating = None;
        }
        self.apply_layout(&reset)
    }

    pub(crate) fn set_band_visible_by_widget(&mut self, band: WidgetId, visible: bool) {
        if let Some(state) = self.bands.iter_mut().find(|state| state.id == band) {
            state.visible = visible;
        }
    }

    pub(crate) fn clear_floating(&mut self, band: WidgetId) {
        if let Some(state) = self.bands.iter_mut().find(|state| state.id == band) {
            state.floating = None;
        }
    }

    pub(crate) fn set_floating_rect(&mut self, band: WidgetId, rect: Rect) {
        if let Some(state) = self.bands.iter_mut().find(|state| state.id == band) {
            state.floating = Some(rect);
        }
    }

    /// Puts a floating band back where it was docked, after a double-click on its caption.
    pub(crate) fn redock_user(&mut self, band: WidgetId, cx: &mut EventCx<'_, M>) {
        if let Some(state) = self.bands.iter_mut().find(|state| state.id == band)
            && state.floating.take().is_some()
        {
            state.visible = true;
            self.actions.push(ToolBandAction::Redock { band });
            self.emit_layout(cx);
            cx.notify = Some(Notify::Layout);
        }
    }

    fn emit_layout(&self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_layout_change {
            cx.emit(message());
        }
    }

    fn row_height(&self, metrics: &ThemeMetrics) -> i32 {
        self.bands
            .iter()
            .map(|band| {
                metrics.toolbar_border
                    + if band.flat { 0 } else { metrics.toolbar_margin }
                    + if band.captions {
                        band.button_height.max(36)
                    } else {
                        band.button_height
                    }
                    + 3
            })
            .max()
            .unwrap_or(29)
    }

    /// The band a host point would drop into: the row under it (or a new row below) and the
    /// x offset.
    fn drop_target(&self, point: Point) -> (u32, i32) {
        let mut row = self.rows.len() as u32;
        for (index, info) in self.rows.iter().enumerate() {
            if point.y < info.y + info.height {
                row = index as u32;
                break;
            }
        }
        (row, point.x.max(0))
    }

    fn reorder(&mut self, band: WidgetId, point: Point) {
        let (target_row, drop_x) = self.drop_target(point);
        let mut visible: Vec<usize> = self
            .bands
            .iter()
            .enumerate()
            .filter(|(_, band)| band.visible && band.floating.is_none())
            .map(|(index, _)| index)
            .collect();
        visible.sort_by_key(|index| {
            let band = &self.bands[*index];
            (band.row, band.offset, band.order)
        });
        let dragged = visible
            .iter()
            .copied()
            .find(|index| self.bands[*index].id == band);
        let mut rows: Vec<Vec<usize>> = Vec::new();
        for index in visible {
            if Some(index) == dragged {
                continue;
            }
            let row = self.bands[index].row as usize;
            if rows.len() <= row {
                rows.resize(row + 1, Vec::new());
            }
            rows[row].push(index);
        }
        let Some(dragged) = dragged else { return };
        let target_row = target_row as usize;
        if target_row >= rows.len() {
            rows.push(Vec::new());
        }
        let target_row = target_row.min(rows.len() - 1);
        let midpoint = |band: &BandState| band.rect.x + band.rect.width / 2;
        let insert = rows[target_row]
            .iter()
            .position(|index| drop_x < midpoint(&self.bands[*index]))
            .unwrap_or(rows[target_row].len());
        rows[target_row].insert(insert, dragged);
        rows.retain(|row| !row.is_empty());
        for (row, indices) in rows.into_iter().enumerate() {
            for (offset, index) in indices.into_iter().enumerate() {
                self.bands[index].row = row as u32;
                self.bands[index].offset = offset as i32;
            }
        }
    }

    fn queue_float(&mut self, band: WidgetId, point: Point) {
        let Some(state) = self.bands.iter_mut().find(|state| state.id == band) else {
            return;
        };
        let width = state.rect.width.max(120) + 8;
        let height = state.rect.height + 26;
        let rect = Rect::new(point.x - 20, point.y - 8, width, height);
        state.floating = Some(rect);
        self.actions.push(ToolBandAction::Float { band, rect });
    }

    /// Handles the toolbar's gripper, overflow and context events.
    pub(crate) fn band_event(&mut self, band: WidgetId, event: BandEvent, cx: &mut EventCx<'_, M>) {
        match event {
            BandEvent::Drag { phase, point, .. } => {
                let Some(state) = self.bands.iter().find(|state| state.id == band) else {
                    return;
                };
                let host_point = Point::new(state.rect.x + point.x, state.rect.y + point.y);
                match phase {
                    BandDragPhase::Start => {
                        self.drag = Some(DragState { band, moved: false });
                        self.preview = Some((host_point.y, host_point.x));
                    }
                    BandDragPhase::Move => {
                        if let Some(drag) = self.drag.as_mut().filter(|drag| drag.band == band) {
                            drag.moved = true;
                            self.preview = Some((host_point.y, host_point.x));
                            cx.request_redraw();
                        }
                    }
                    BandDragPhase::End => {
                        let drag = self.drag.take().filter(|drag| drag.band == band);
                        self.preview = None;
                        let Some(drag) = drag else {
                            cx.request_redraw();
                            return;
                        };
                        let size = self.base.size();
                        // A drop in the strip just below the last row makes a new row;
                        // dropping farther away (or outside the width) floats the band.
                        let in_host = host_point.x >= 0
                            && host_point.x < size.width
                            && host_point.y >= 0
                            && host_point.y <= size.height + 24;
                        if drag.moved && !in_host {
                            self.queue_float(band, host_point);
                            self.emit_layout(cx);
                            cx.notify = Some(Notify::Layout);
                        } else if drag.moved {
                            self.reorder(band, host_point);
                            self.emit_layout(cx);
                            cx.notify = Some(Notify::Layout);
                        }
                        cx.request_redraw();
                    }
                }
            }
            BandEvent::DoubleClick => {
                let point = self
                    .bands
                    .iter()
                    .find(|state| state.id == band)
                    .map(|state| Point::new(state.rect.x, state.rect.bottom()))
                    .unwrap_or_default();
                self.queue_float(band, point);
                self.emit_layout(cx);
                cx.notify = Some(Notify::Layout);
            }
            BandEvent::ContextMenu { point } => {
                let anchor = self
                    .bands
                    .iter()
                    .find(|state| state.id == band)
                    .map(|state| Rect::new(state.rect.x + point.x, state.rect.y + point.y, 1, 1))
                    .unwrap_or_default();
                self.open_context_menu(anchor, cx);
            }
            BandEvent::ButtonVisibility { index, visible } => {
                let Some(state) = self.bands.iter_mut().find(|state| state.id == band) else {
                    return;
                };
                // The toolbar's button index counts separators; the saved list does not.
                if let Some(slot) = state.button_slots.iter().position(|slot| *slot == index)
                    && let Some(visible_slot) = state.buttons.get_mut(slot)
                {
                    *visible_slot = visible;
                }
                self.emit_layout(cx);
            }
            BandEvent::Customize => {
                if let Some(message) = &self.on_customize {
                    cx.emit(message());
                }
            }
        }
    }

    fn open_context_menu(&mut self, anchor: Rect, cx: &mut EventCx<'_, M>) {
        let mut menu = Menu::new();
        for (index, band) in self.bands.iter().enumerate() {
            menu = menu.item(
                MenuItem::new(&band.title)
                    .checked(band.visible)
                    .command(index as u64),
            );
        }
        menu = menu.separator();
        menu = menu.item(
            MenuItem::new(cx.strings.customize.menu_item.as_ref()).command(CUSTOMIZE_COMMAND),
        );
        cx.popup_widget_menu(menu, anchor, crate::popup::Placement::At);
    }

    fn toggle_band(&mut self, id: &str, visible: bool, cx: &mut EventCx<'_, M>) {
        self.set_band_visible(id, visible);
        self.emit_layout(cx);
        cx.notify = Some(Notify::Layout);
    }
}

impl<M: 'static> Default for ToolBand<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> Container for ToolBand<M> {}

impl<M: 'static> WidgetImpl<M> for ToolBand<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::ToolBar,
            name: "Toolbars".to_owned(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn wants_all_buttons(&self) -> bool {
        true
    }

    fn needs_child_sizes(&self) -> bool {
        true
    }

    fn custom_layout_sized(
        &mut self,
        size: Size,
        children: &[WidgetId],
        sizes: &[Size],
        _font: Option<&crate::Font>,
        _style: crate::TextStyle,
        _metrics: &ThemeMetrics,
    ) -> Option<Vec<ChildPlacement>> {
        if self.initial.is_none() {
            self.initial = Some(self.layout());
        }
        let host_width = size.width;
        let mut placements = vec![
            ChildPlacement {
                rect: Rect::default(),
                visible: false,
                active: false,
                document: false,
                pinned: false,
                tabbed: false,
                mdi: None,
            };
            children.len()
        ];
        let mut rows: BTreeMap<u32, Vec<(usize, usize, Size)>> = BTreeMap::new();
        for (child_index, child) in children.iter().enumerate() {
            let Some(band_index) = self.bands.iter().position(|band| band.id == *child) else {
                continue;
            };
            let band = &self.bands[band_index];
            if !band.visible || band.floating.is_some() {
                continue;
            }
            let child_size = sizes.get(child_index).copied().unwrap_or(Size::new(0, 27));
            rows.entry(band.row)
                .or_default()
                .push((band_index, child_index, child_size));
        }
        self.rows.clear();
        let mut y = 0;
        for (_, mut bands) in rows {
            bands.sort_by_key(|(band_index, _, _)| {
                let band = &self.bands[*band_index];
                (band.offset, band.order)
            });
            let height = bands
                .iter()
                .map(|(_, _, child_size)| child_size.height)
                .max()
                .unwrap_or(27);
            let row_index = self.rows.len() as u32;
            let mut x = 0;
            for (band_index, child_index, child_size) in bands {
                let band = &mut self.bands[band_index];
                band.row = row_index;
                // A band starts at its offset, but never before the previous band's end:
                // the default offsets are all zero and must pack left to right.
                x = band.offset.max(x);
                let available = (host_width - x).max(0);
                let width = child_size.width.max(0).min(available);
                let rect = Rect::new(x, y, width, height);
                band.rect = rect;
                placements[child_index] = ChildPlacement {
                    rect,
                    visible: width > 0,
                    active: false,
                    document: false,
                    pinned: false,
                    tabbed: false,
                    mdi: None,
                };
                x += width;
            }
            self.rows.push(RowInfo { y, height });
            y += height;
        }
        Some(placements)
    }

    fn preferred_size_themed(
        &self,
        _font: Option<&crate::Font>,
        _style: crate::TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<Size> {
        let row_height = self.row_height(metrics);
        let rows = self
            .bands
            .iter()
            .filter(|band| band.visible && band.floating.is_none())
            .map(|band| band.row)
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        Some(Size::new(self.base.bounds.width, rows as i32 * row_height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let command_bar = cx.command_bar_style;
        for row in &self.rows {
            let row_rect = Rect::new(rect.x, rect.y + row.y, rect.width, row.height);
            if command_bar.is_flat() {
                let colors = flat_colors(cx.scheme);
                cx.list().fill_rect(row_rect, colors.bar);
                cx.list().fill_rect(
                    Rect::new(row_rect.x, row_rect.bottom() - 1, row_rect.width, 1),
                    colors.separator,
                );
            } else if !cx.nine_slice_named("ToolBar.Background.Normal", row_rect) {
                let face = cx.scheme.button_face;
                let shadow = cx.scheme.button_shadow;
                let highlight = cx.scheme.button_highlight;
                cx.list().fill_rect(row_rect, face);
                cx.list()
                    .fill_rect(Rect::new(row_rect.x, row_rect.y, row_rect.width, 1), shadow);
                cx.list().fill_rect(
                    Rect::new(row_rect.x, row_rect.y + 1, row_rect.width, 1),
                    highlight,
                );
            }
        }
    }

    fn paint_overlay(&self, cx: &mut PaintCx<'_>) {
        let Some((y, x)) = self.preview else {
            return;
        };
        let row = self
            .rows
            .iter()
            .find(|row| y < row.y + row.height)
            .map(|row| row.y)
            .unwrap_or_else(|| self.rows.last().map_or(0, |row| row.y + row.height));
        let rect = Rect::new(cx.rect.x + x, cx.rect.y + row, 2, 29);
        let highlight = cx.scheme.highlight;
        cx.list().fill_rect(rect, highlight);
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if event.button == crate::input::MouseButton::Right && event.kind == PointerKind::Down {
            self.open_context_menu(Rect::new(event.position.x, event.position.y, 1, 1), cx);
        }
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        if command == CUSTOMIZE_COMMAND {
            if let Some(message) = &self.on_customize {
                cx.emit(message());
            }
            return;
        }
        let Some(band) = self.bands.get(command as usize) else {
            return;
        };
        let (id, visible) = (band.band_id.clone(), band.visible);
        self.toggle_band(&id, !visible, cx);
    }
}

impl<M: 'static> Widget<M> for ToolBand<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_round_trips() {
        let layout = ToolBandLayout {
            bands: vec![ToolBandEntry {
                id: "standard".into(),
                caption: "Standard".into(),
                row: 1,
                offset: 4,
                visible: true,
                floating: None,
                buttons: vec![true, false],
            }],
        };
        let text = layout.save();
        assert_eq!(ToolBandLayout::load(&text).expect("the RON loads"), layout);
    }

    #[test]
    fn layout_saved_before_the_caption_rename_still_loads() {
        let old = r#"(
    bands: [
        (
            id: "standard",
            title: "Standard",
            row: 1,
            offset: 4,
            visible: true,
            floating: None,
            buttons: [true, false],
        ),
    ],
)"#;
        let layout = ToolBandLayout::load(old).expect("a layout saved by the old code loads");
        assert_eq!(layout.bands[0].caption, "Standard");
        assert!(layout.save().contains("title: \"Standard\""));
        assert_eq!(
            ToolBandLayout::load(&layout.save()).expect("the RON loads"),
            layout
        );
    }
}
