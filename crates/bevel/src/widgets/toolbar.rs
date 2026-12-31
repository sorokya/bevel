//! Toolbars (comctl32's `ToolbarWindow32`, VCL's `TToolBar` and `TToolButton`).
//!
//! Measured on Windows 98 WordPad and Windows 2000 Explorer, with Wine's `toolbar.c` for
//! what no screenshot shows: 23×22 buttons with a 16×16 image, raised like push buttons
//! (VCL's default) or flat with a thin frame under the pointer, checked buttons sunken over
//! a dither, disabled images embossed, 8 px separators (an etched line when flat), and an
//! 11 px drop-down arrow part. A larger image list grows captioned buttons (the 24×24
//! labeled mail-client bars), and a toolbar without images centers text-only captions.

use crate::{
    command_bar::{self, CommandBarStyle, flat_colors},
    geometry::{Point, Rect, Size},
    image::ImageList,
    menu::{Menu, MenuItem},
    paint::PaintCx,
    scroll::checker,
    text::{Font, TextStyle},
    theme::classic::frame_rect,
    theme::{Edge, ThemeMetrics},
    widget::{
        AccessibilityCx, Accessible, AccessibleChild, Align, Base, EventCx, Notify, PointerEvent,
        PointerKind, Role, Widget, common_widget_methods, sealed::WidgetImpl,
    },
    widgets::tool_band::{BandDragPhase, BandEvent},
};

/// The drop-down arrow part, kept as the Classic fallback glyph width.
#[allow(dead_code)]
const ARROW_PART: i32 = 11;
const ARROW: [&str; 3] = ["#####", ".###.", "..#.."];
/// The width of the overflow chevron button at a band's right end (`TBSTYLE_EX_DRAWDDARROWS`
/// era toolbars reserve 13 px).
const CHEVRON_WIDTH: i32 = 13;
/// The overflow menu's Customize command.
pub(crate) const CUSTOMIZE_COMMAND: u64 = 0xFFFF;
/// Two stacked down chevrons, the VS2002/Office XP overflow glyph.
const DOUBLE_CHEVRON: [&str; 7] = [
    "#...#", ".#.#.", "..#..", ".....", "#...#", ".#.#.", "..#..",
];
/// A Classic band's raised drag bars: a two-column grip 7 px wide.
const CLASSIC_GRIP_WIDTH: i32 = 7;

/// What a [`ToolBar`] tells its [`ToolBand`](crate::ToolBand) host when it is added.
#[derive(Debug, Clone)]
pub(crate) struct BandSpec {
    pub id: String,
    pub caption: String,
    pub row: Option<u32>,
    pub offset: Option<i32>,
    pub visible: bool,
    pub flat: bool,
    pub button_height: i32,
    /// Captions under the images (the tallest toolbar row).
    pub captions: bool,
    pub buttons: Vec<bool>,
    /// The actual button index of each saved (non-separator) entry.
    pub button_slots: Vec<usize>,
}

/// What a toolbar button is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToolButtonStyle {
    /// Clicks send its message (`tbsButton`).
    Button,
    /// Stays down when clicked, until clicked again (`tbsCheck`); with `grouped`, like a
    /// radio button among its neighbors.
    Check,
    /// A button with an arrow part that drops down a menu (`tbsDropDown`).
    DropDown,
    /// A gap (`tbsSeparator`); an etched line on a flat toolbar.
    Separator,
    /// A gap with an etched line (`tbsDivider`).
    Divider,
}

/// One button of a [`ToolBar`] (VCL's `TToolButton`).
pub struct ToolButton<M> {
    style: ToolButtonStyle,
    caption: String,
    image: Option<usize>,
    enabled: bool,
    down: bool,
    grouped: bool,
    allow_all_up: bool,
    /// Whether the button is shown (the Customize dialog's per-button check).
    visible: bool,
    /// A separator's width.
    width: i32,
    hint: String,
    /// Its image in the app's shared menu image list, for the overflow menu.
    menu_image: Option<usize>,
    on_click: Option<Box<dyn Fn() -> M>>,
    menu: Option<Menu<M>>,
}

impl<M> std::fmt::Debug for ToolButton<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolButton")
            .field("style", &self.style)
            .field("caption", &self.caption)
            .field("image", &self.image)
            .field("enabled", &self.enabled)
            .field("down", &self.down)
            .finish_non_exhaustive()
    }
}

impl<M> ToolButton<M> {
    fn with_style(style: ToolButtonStyle, caption: impl Into<String>) -> Self {
        let caption = caption.into();
        // A Win32 toolbar shows the button's text as its tooltip unless the app sets another.
        let hint = if matches!(style, ToolButtonStyle::Separator | ToolButtonStyle::Divider) {
            String::new()
        } else {
            caption.clone()
        };
        Self {
            style,
            caption,
            image: None,
            enabled: true,
            down: false,
            grouped: false,
            allow_all_up: false,
            visible: true,
            width: 8,
            hint,
            menu_image: None,
            on_click: None,
            menu: None,
        }
    }

    /// A push button. The caption shows only on a toolbar with captions.
    pub fn new(caption: impl Into<String>) -> Self {
        Self::with_style(ToolButtonStyle::Button, caption)
    }

    /// A button that stays down (`tbsCheck`).
    pub fn check(caption: impl Into<String>) -> Self {
        Self::with_style(ToolButtonStyle::Check, caption)
    }

    /// A button with an arrow that drops `menu` down (`tbsDropDown`).
    pub fn drop_down(caption: impl Into<String>, menu: Menu<M>) -> Self {
        Self {
            menu: Some(menu),
            ..Self::with_style(ToolButtonStyle::DropDown, caption)
        }
    }

    /// An 8 px gap.
    pub fn separator() -> Self {
        Self::with_style(ToolButtonStyle::Separator, "")
    }

    /// An 8 px gap with an etched line.
    pub fn divider() -> Self {
        Self::with_style(ToolButtonStyle::Divider, "")
    }

    /// The index of its image in the toolbar's image list.
    pub fn image(mut self, index: usize) -> Self {
        self.image = Some(index);
        self
    }

    /// Enables or disables the button.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Starts down (checked).
    pub fn down(mut self, down: bool) -> Self {
        self.down = down;
        self
    }

    /// Makes a check button one of a group of neighboring grouped buttons, only one of
    /// which is down (VCL's `Grouped`).
    pub fn grouped(mut self, grouped: bool) -> Self {
        self.grouped = grouped;
        self
    }

    /// Lets the down button of a group be clicked up, leaving none down (`AllowAllUp`).
    pub fn allow_all_up(mut self, allow: bool) -> Self {
        self.allow_all_up = allow;
        self
    }

    /// Shows or hides the button (`TBSTATE_HIDDEN`).
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// The image shown in the overflow menu (the button's toolbar image by default).
    pub fn menu_image(mut self, index: usize) -> Self {
        self.menu_image = Some(index);
        self
    }

    /// Whether the button shows.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// A separator's width (8 by default).
    pub fn width(mut self, width: i32) -> Self {
        self.width = width;
        self
    }

    /// The tooltip text.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Sends `message` on a click.
    #[doc(alias = "OnClick")]
    pub fn on_click(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_click = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes on a click (for a message that depends on
    /// captured state).
    #[doc(alias = "OnClick")]
    pub fn on_click_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_click = Some(Box::new(message));
        self
    }

    fn is_gap(&self) -> bool {
        matches!(
            self.style,
            ToolButtonStyle::Separator | ToolButtonStyle::Divider
        )
    }
}

/// Which part of a button the pointer is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hit {
    index: usize,
    /// The arrow part of a drop-down button.
    arrow: bool,
}

/// The parts of a band that fit in a given width.
struct OverflowLayout {
    rects: Vec<Option<Rect>>,
    hidden: Vec<usize>,
    chevron: Option<Rect>,
}

/// A row of buttons with images (VCL's `TToolBar`): aligned to the top of its parent,
/// 29 px tall, with raised 23×22 buttons, or flat ones with `flat(true)`.
pub struct ToolBar<M> {
    base: Base,
    buttons: Vec<ToolButton<M>>,
    images: Option<ImageList>,
    flat: bool,
    /// Always draws a push-button face behind every button, as a row of VCL `TSpeedButton`s
    /// (the DB navigator), instead of the toolbar's usually flat normal state.
    button_faces: bool,
    transparent: bool,
    list: bool,
    show_captions: bool,
    button_size: Size,
    /// The button under the pointer.
    hot: Option<Hit>,
    /// The button held down by the mouse.
    pressed: Option<Hit>,
    /// A band id in a [`ToolBand`](crate::ToolBand) host; `None` is an ordinary toolbar.
    band_id: Option<String>,
    band_caption: Option<String>,
    band_row: Option<u32>,
    band_offset: Option<i32>,
    /// The gripper is under the pointer (Classic draws the raised bars only then).
    grip_hot: bool,
    /// The overflow chevron is hot or held down.
    chevron_hot: bool,
    chevron_pressed: bool,
    /// A band drag started on the gripper.
    band_drag: Option<BandDrag>,
}

#[derive(Debug, Clone, Copy)]
struct BandDrag {
    start: Point,
    moved: bool,
    clicks: u8,
}

impl<M> std::fmt::Debug for ToolBar<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolBar")
            .field("base", &self.base)
            .field("buttons", &self.buttons)
            .field("flat", &self.flat)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> ToolBar<M> {
    /// An empty, auto-sized toolbar aligned to the top.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{ToolBar, ToolButton, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(
    ///     ToolBar::new()
    ///         .button(ToolButton::new("&Open"))
    ///         .button(ToolButton::separator())
    ///         .button(ToolButton::check("&Grid")),
    /// );
    /// # }
    /// ```
    pub fn new() -> Self {
        let mut base = Base::with_size(150, 29);
        base.align = Align::Top;
        base.auto_size = true;
        Self {
            base,
            buttons: Vec::new(),
            images: None,
            flat: false,
            button_faces: false,
            transparent: false,
            list: false,
            show_captions: false,
            button_size: Size::new(23, 22),
            hot: None,
            pressed: None,
            band_id: None,
            band_caption: None,
            band_row: None,
            band_offset: None,
            grip_hot: false,
            chevron_hot: false,
            chevron_pressed: false,
            band_drag: None,
        }
    }

    common_widget_methods!();

    /// Makes this toolbar a named band in a [`ToolBand`](crate::ToolBand) host.
    pub fn band(mut self, id: impl Into<String>, caption: impl Into<String>) -> Self {
        self.band_id = Some(id.into());
        self.band_caption = Some(caption.into());
        self
    }

    /// The band's initial row (0 is the first row). Without it a band starts a new row.
    pub fn band_row(mut self, row: u32) -> Self {
        self.band_row = Some(row);
        self
    }

    /// The band's initial x offset within its row. Rows are packed after a drop.
    pub fn band_offset(mut self, offset: i32) -> Self {
        self.band_offset = Some(offset);
        self
    }

    /// The band's stable id, when it is a named band.
    pub fn band_id(&self) -> Option<&str> {
        self.band_id.as_deref()
    }

    /// The band's title, when it is a named band.
    pub fn band_caption(&self) -> Option<&str> {
        self.band_caption.as_deref()
    }

    /// The band grip's accessible node. The retained tree exposes one node per widget, so
    /// this is for the AccessKit wiring still to come; the band itself is the toolbar role.
    pub fn grip_accessibility(&self) -> Option<Accessible> {
        self.band_id.as_ref().map(|_| Accessible {
            role: Role::ToolBarGrip,
            name: format!("Move {}", self.band_caption.as_deref().unwrap_or("toolbar")),
            value: None,
            checked: None,
            description: Some("Drag the band or double-click to float it".to_owned()),
        })
    }

    pub(crate) fn set_band_caption(&mut self, caption: impl Into<String>) {
        self.band_caption = Some(caption.into());
    }

    pub(crate) fn band_spec(&self) -> Option<BandSpec> {
        Some(BandSpec {
            id: self.band_id.clone()?,
            caption: self
                .band_caption
                .clone()
                .unwrap_or_else(|| self.band_id.clone().unwrap_or_default()),
            row: self.band_row,
            offset: self.band_offset,
            visible: self.base.visible,
            flat: self.flat,
            button_height: self.button_size.height,
            captions: self.show_captions && !self.list,
            buttons: self
                .buttons
                .iter()
                .filter(|button| !button.is_gap())
                .map(|button| button.visible)
                .collect(),
            button_slots: self
                .buttons
                .iter()
                .enumerate()
                .filter(|(_, button)| !button.is_gap())
                .map(|(index, _)| index)
                .collect(),
        })
    }

    /// The overflow chevron's rectangle for a band `width` px wide, if buttons don't fit.
    pub fn chevron_rect_at(
        &self,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        command_bar: CommandBarStyle,
    ) -> Option<Rect> {
        self.overflow_layout(width, font, style, metrics, command_bar)
            .chevron
    }

    /// The indices of the visible buttons the band is too narrow to show.
    pub fn hidden_buttons_at(
        &self,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        command_bar: CommandBarStyle,
    ) -> Vec<usize> {
        self.overflow_layout(width, font, style, metrics, command_bar)
            .hidden
    }

    /// Whether the band `width` px wide would show the overflow chevron.
    pub fn overflows_at(&self, width: i32) -> bool {
        self.overflow_layout(
            width,
            None,
            TextStyle::default(),
            &ThemeMetrics::default(),
            CommandBarStyle::Native,
        )
        .chevron
        .is_some()
    }

    /// A button's visibility (the Customize dialog's check state).
    pub fn is_button_visible(&self, index: usize) -> bool {
        self.buttons.get(index).is_some_and(|button| button.visible)
    }

    /// Shows or hides a button without sending a message.
    pub fn set_button_visible(&mut self, index: usize, visible: bool) {
        if let Some(button) = self.buttons.get_mut(index) {
            button.visible = visible;
        }
    }

    /// Inserts `button` at `index` (clamped to the end).
    pub fn insert_button(&mut self, index: usize, button: ToolButton<M>) {
        let index = index.min(self.buttons.len());
        self.buttons.insert(index, button);
    }

    /// Removes and returns the button at `index`, if it exists.
    pub fn remove_button(&mut self, index: usize) -> Option<ToolButton<M>> {
        (index < self.buttons.len()).then(|| self.buttons.remove(index))
    }

    /// The app-supplied image list (new bands get it from their host).
    pub fn images(&self) -> Option<&ImageList> {
        self.images.as_ref()
    }

    /// Leaves the parent's background showing through between the buttons (the common
    /// dialog toolbars sit directly on the dialog face).
    pub fn transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self
    }

    /// Adds a button.
    pub fn button(mut self, button: ToolButton<M>) -> Self {
        self.buttons.push(button);
        self
    }

    /// The images the buttons show (VCL's `Images`). With captions shown, a 24×24 or 32×32
    /// list makes the measured large labeled buttons; without a list the captions are
    /// centered in text-only buttons.
    pub fn with_images(mut self, images: ImageList) -> Self {
        self.images = Some(images);
        self
    }

    /// Replaces the button images without rebuilding the toolbar or changing button
    /// visibility, enabled or checked state. Silent.
    pub fn set_images(&mut self, images: ImageList) {
        self.images = Some(images);
    }

    /// Flat buttons, framed only under the pointer (VCL's `Flat`, IE4 and later).
    pub fn flat(mut self, flat: bool) -> Self {
        self.flat = flat;
        self
    }

    /// Draws a push-button face behind every button in every theme, using
    /// `Button.PushButton.*` in XP/Vista and the raised Classic bevel in Classic. VCL's
    /// `TToolBar` normally paints a flat normal state; a row of `TSpeedButton`s (the DB
    /// navigator) always shows its faces.
    pub fn button_faces(mut self, faces: bool) -> Self {
        self.button_faces = faces;
        self
    }

    /// Captions right of the images instead of below them (VCL's `List`).
    pub fn list(mut self, list: bool) -> Self {
        self.list = list;
        self
    }

    /// Shows the buttons' captions (VCL's `ShowCaptions`).
    pub fn show_captions(mut self, show: bool) -> Self {
        self.show_captions = show;
        self
    }

    /// The size of buttons without captions (23×22).
    pub fn button_size(mut self, width: i32, height: i32) -> Self {
        self.button_size = Size::new(width, height);
        self
    }

    /// How many buttons (separators included) the bar has.
    pub fn button_count(&self) -> usize {
        self.buttons.len()
    }

    /// Whether the button at `index` is down (checked).
    pub fn is_down(&self, index: usize) -> bool {
        self.buttons.get(index).is_some_and(|b| b.down)
    }

    /// Puts a check button down or up, without sending a message. Putting a grouped button
    /// down raises the rest of its group.
    pub fn set_down(&mut self, index: usize, down: bool) {
        if index >= self.buttons.len() {
            return;
        }
        if down && self.buttons[index].grouped {
            for i in self.group(index) {
                self.buttons[i].down = false;
            }
        }
        self.buttons[index].down = down;
    }

    /// Whether the button at `index` is enabled.
    pub fn is_button_enabled(&self, index: usize) -> bool {
        self.buttons.get(index).is_some_and(|b| b.enabled)
    }

    /// Enables or disables the button at `index`, silently.
    pub fn set_button_enabled(&mut self, index: usize, enabled: bool) {
        if let Some(button) = self.buttons.get_mut(index) {
            button.enabled = enabled;
        }
    }

    /// The tooltip text of a button.
    pub fn button_hint(&self, index: usize) -> Option<&str> {
        self.buttons.get(index).map(|b| b.hint.as_str())
    }

    /// The neighbors grouped with `index`: the run of grouped check buttons around it.
    fn group(&self, index: usize) -> std::ops::Range<usize> {
        let grouped = |i: usize| {
            self.buttons
                .get(i)
                .is_some_and(|b| b.grouped && b.style == ToolButtonStyle::Check)
        };
        let mut start = index;
        while start > 0 && grouped(start - 1) {
            start -= 1;
        }
        let mut end = index + 1;
        while grouped(end) {
            end += 1;
        }
        start..end
    }

    fn text_height(font: Option<&Font>) -> i32 {
        crate::widgets::list::row_height(font)
    }

    /// The size of every non-separator button, and each button's own width.
    fn button_metrics(
        &self,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> (i32, Vec<i32>) {
        let measure = |text: &str| crate::text::measure(font, text, style).width;
        let captions = self.show_captions;
        let has_images = self.images.is_some();
        let image_height = self
            .images
            .as_ref()
            .map_or(16, |list| list.image_size().height);
        let height = if captions && !self.list && has_images {
            // The image 3 px down, the caption 1 px below it, 3 px under the caption. Large
            // 24×24 or 32×32 buttons (the 2001–2002 mail clients) grow with their images.
            (3 + image_height + 1 + Self::text_height(font) + 3).max(self.button_size.height)
        } else {
            self.button_size.height
        };
        // Buttons share one width, except in list style where each fits its caption.
        let base_width = self.button_size.width.max(metrics.toolbar_button_width);
        let uniform = if captions && !self.list {
            self.buttons
                .iter()
                .filter(|b| !b.is_gap())
                .map(|b| measure(&b.caption) + 8)
                .fold(base_width, i32::max)
        } else {
            base_width
        };
        let widths = self
            .buttons
            .iter()
            .map(|b| {
                if b.is_gap() {
                    return b.width;
                }
                let mut w = uniform;
                if captions && self.list && !b.caption.is_empty() {
                    w = if has_images {
                        3 + 16 + 4 + measure(&b.caption) + 5
                    } else {
                        measure(&b.caption) + 8
                    };
                }
                if b.style == ToolButtonStyle::DropDown {
                    w += metrics.toolbar_arrow_width;
                }
                w
            })
            .collect();
        (height, widths)
    }

    /// Each button's rectangle, relative to the toolbar. Exposed inside the crate so the
    /// test harness can assert the measured common-dialog toolbar geometry.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn button_rects(
        &self,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        command_bar: CommandBarStyle,
    ) -> Vec<Rect> {
        self.layout(font, style, metrics, command_bar)
    }

    /// Each button's rectangle, relative to the toolbar.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))] // the test helper is native-only
    fn layout(
        &self,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        command_bar: CommandBarStyle,
    ) -> Vec<Rect> {
        let (height, widths) = self.button_metrics(font, style, metrics);
        let top = self.top(metrics);
        let mut x = if command_bar.is_flat() {
            command_bar::GRIP_WIDTH
        } else {
            0
        };
        widths
            .into_iter()
            .map(|w| {
                let rect = Rect::new(x, top, w, height);
                x += w;
                rect
            })
            .collect()
    }

    fn top(&self, metrics: &ThemeMetrics) -> i32 {
        metrics.toolbar_border + if self.flat { 0 } else { metrics.toolbar_margin }
    }

    /// The visible buttons, hidden overflow and chevron rectangle for a band `width` wide.
    fn overflow_layout(
        &self,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        command_bar: CommandBarStyle,
    ) -> OverflowLayout {
        let (height, widths) = self.button_metrics(font, style, metrics);
        let top = self.top(metrics);
        let start = if command_bar.is_flat() {
            command_bar::GRIP_WIDTH
        } else {
            0
        };
        let mut rects = vec![None; self.buttons.len()];
        let available = (width - start).max(0);
        let total: i32 = self
            .buttons
            .iter()
            .zip(&widths)
            .filter(|(button, _)| button.visible)
            .map(|(_, width)| *width)
            .sum();
        // Only a band owns the overflow chevron. An ordinary toolbar keeps the pre-band
        // behavior: buttons past its width are simply clipped.
        if total <= available || self.band_id.is_none() {
            let mut x = start;
            for (index, (button, w)) in self.buttons.iter().zip(&widths).enumerate() {
                if !button.visible {
                    continue;
                }
                rects[index] = Some(Rect::new(x, top, *w, height));
                x += w;
            }
            return OverflowLayout {
                rects,
                hidden: Vec::new(),
                chevron: None,
            };
        }
        if width < CHEVRON_WIDTH {
            return OverflowLayout {
                rects,
                hidden: self
                    .buttons
                    .iter()
                    .enumerate()
                    .filter(|(_, button)| button.visible)
                    .map(|(index, _)| index)
                    .collect(),
                chevron: None,
            };
        }
        let limit = width - CHEVRON_WIDTH;
        let mut x = start;
        let mut hidden = Vec::new();
        for (index, (button, w)) in self.buttons.iter().zip(&widths).enumerate() {
            if !button.visible {
                continue;
            }
            if x + w <= limit {
                rects[index] = Some(Rect::new(x, top, *w, height));
                x += w;
            } else {
                hidden.push(index);
            }
        }
        let chevron = Some(Rect::new(
            x.clamp(start, width - CHEVRON_WIDTH),
            top,
            CHEVRON_WIDTH,
            height,
        ));
        OverflowLayout {
            rects,
            hidden,
            chevron,
        }
    }

    fn hit(
        &self,
        point: Point,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        command_bar: CommandBarStyle,
    ) -> Option<Hit> {
        let rects = self.overflow_layout(self.base.size().width, font, style, metrics, command_bar);
        let (index, rect) = rects.rects.iter().enumerate().find_map(|(index, rect)| {
            rect.filter(|rect| rect.contains(point)).map(|r| (index, r))
        })?;
        let button = &self.buttons[index];
        if button.is_gap() || !button.enabled {
            return None;
        }
        let arrow = button.style == ToolButtonStyle::DropDown
            && point.x >= rect.right() - metrics.toolbar_arrow_width;
        Some(Hit { index, arrow })
    }

    fn click(&mut self, index: usize, cx: &mut EventCx<'_, M>) {
        let button = &self.buttons[index];
        if button.style == ToolButtonStyle::Check {
            let down = !button.down;
            let in_group = button.grouped && self.group(index).len() > 1;
            // The down button of a group stays down unless the group allows all up.
            if down || !in_group || button.allow_all_up {
                self.set_down(index, down);
            }
        }
        if let Some(message) = &self.buttons[index].on_click {
            cx.emit(message());
        }
        cx.request_redraw();
    }

    /// The overflow popup: the buttons the band is too narrow to show, an Add or Remove
    /// Buttons check-list, and Customize.
    fn open_overflow(&mut self, anchor: Rect, cx: &mut EventCx<'_, M>) {
        let layout = self.overflow_layout(
            self.base.size().width,
            cx.font(),
            cx.style,
            &cx.metrics,
            cx.command_bar_style,
        );
        let mut menu = Menu::new();
        for (slot, &index) in layout.hidden.iter().enumerate() {
            let button = &self.buttons[index];
            let mut item = MenuItem::new(if button.caption.is_empty() {
                cx.strings.customize.unnamed_button.as_ref()
            } else {
                &button.caption
            });
            if let Some(image) = button.menu_image.or(button.image) {
                item = item.image(image);
            }
            menu = menu.item(item.command(slot as u64));
        }
        if !layout.hidden.is_empty() {
            menu = menu.separator();
        }
        let mut add_remove = Menu::new();
        for (index, button) in self.buttons.iter().enumerate() {
            if button.is_gap() {
                continue;
            }
            add_remove = add_remove.item(
                MenuItem::new(if button.caption.is_empty() {
                    cx.strings.customize.unnamed_button.as_ref()
                } else {
                    &button.caption
                })
                .checked(button.visible)
                .command(0x1000 + index as u64),
            );
        }
        menu = menu.submenu(
            cx.strings.customize.add_or_remove_buttons.as_ref(),
            add_remove,
        );
        menu = menu.separator();
        menu = menu.item(
            MenuItem::new(cx.strings.customize.menu_item.as_ref()).command(CUSTOMIZE_COMMAND),
        );
        cx.popup_widget_menu(menu, anchor, crate::popup::Placement::BelowRight);
        cx.request_redraw();
    }

    fn set_visible_user(&mut self, index: usize, visible: bool, cx: &mut EventCx<'_, M>) {
        if index >= self.buttons.len() {
            return;
        }
        self.buttons[index].visible = visible;
        if self.band_id.is_some() {
            cx.notify = Some(Notify::Band(BandEvent::ButtonVisibility { index, visible }));
        }
        cx.request_redraw();
    }

    /// Paints one button's frame for its state.
    fn paint_frame(&self, cx: &mut PaintCx<'_>, rect: Rect, sunken: bool, hot: bool, down: bool) {
        let s = cx.scheme;
        if self.flat {
            if sunken {
                cx.edge(rect, Edge::SunkenThin);
            } else if hot {
                cx.edge(rect, Edge::RaisedThin);
            }
        } else {
            crate::frame::paint_button_edge(cx.list(), rect, sunken, s);
        }
        // Checked and not under the pointer: the dither inside the edge.
        if down && !hot {
            checker(cx, rect.inset(2), s.pressed_dither());
        }
    }

    /// Draws the dotted gripper at the left of a flat toolbar.
    fn paint_grip(&self, cx: &mut PaintCx<'_>, rect: Rect, colors: &command_bar::FlatColors) {
        let x = rect.x + 3;
        let bottom = rect.bottom() - 4;
        let mut y = rect.y + 4;
        let mut row = 0;
        while y < bottom {
            let dx = row % 2;
            cx.list().fill_rect(Rect::new(x + dx, y, 1, 1), colors.grip);
            cx.list()
                .fill_rect(Rect::new(x + dx + 2, y, 1, 1), colors.grip);
            y += 2;
            row += 1;
        }
    }

    /// A Classic band's raised two-column grip. It is drawn while the pointer is on the
    /// grip (or the band is being dragged) so the frame's at-rest pixels stay identical to
    /// the pre-band toolbars.
    fn paint_classic_grip(&self, cx: &mut PaintCx<'_>, rect: Rect, metrics: &ThemeMetrics) {
        let s = cx.scheme;
        let top = rect.y + self.top(metrics) + 4;
        let bottom = rect.bottom() - 4;
        let x0 = rect.x + 2;
        let mut y = top;
        while y < bottom {
            for x in [x0, x0 + 2] {
                cx.list()
                    .fill_rect(Rect::new(x + 1, y + 1, 1, 1), s.button_shadow);
                cx.list()
                    .fill_rect(Rect::new(x, y, 1, 1), s.button_highlight);
            }
            y += 3;
        }
    }

    /// The overflow chevron: a tiny raised button with two stacked down chevrons, or the
    /// flat command bar's bare hot/pressed rectangle.
    fn paint_chevron(
        &self,
        cx: &mut PaintCx<'_>,
        rect: Rect,
        metrics: &ThemeMetrics,
        command_bar: CommandBarStyle,
    ) {
        let s = cx.scheme;
        let themed = !command_bar.is_flat() && cx.part_named("ToolBar.Button.Normal").is_some();
        let mut color = s.button_text;
        if command_bar.is_flat() {
            let colors = flat_colors(s);
            if self.chevron_pressed {
                cx.list().fill_rect(rect.inset(1), colors.pressed);
                frame_rect(cx.list(), rect.inset(1), colors.hot_border);
            } else if self.chevron_hot {
                cx.list().fill_rect(rect.inset(1), colors.hot);
                frame_rect(cx.list(), rect.inset(1), colors.hot_border);
            }
            color = colors.text;
        } else if themed {
            let name = if self.chevron_pressed {
                "ToolBar.Button.Pressed"
            } else if self.chevron_hot {
                "ToolBar.Button.Hot"
            } else {
                "ToolBar.Button.Normal"
            };
            cx.nine_slice_named(name, rect);
            color = cx.text_color_named("ToolBar.Button.Normal", s.button_text);
        } else if self.chevron_pressed {
            self.paint_frame(cx, rect, true, self.chevron_hot, false);
        } else if self.chevron_hot {
            self.paint_frame(cx, rect, false, true, false);
        }
        let origin = Point::new(
            rect.x + (rect.width - 5) / 2 + i32::from(self.chevron_pressed),
            rect.y + (rect.height - 7) / 2 + i32::from(self.chevron_pressed),
        );
        cx.list().pattern(origin, &DOUBLE_CHEVRON, color);
        let _ = metrics;
    }

    /// An Office XP-era toolbar button: bare at rest, the pale highlight in a 1 px
    /// selection border when hot, the deeper highlight while pressed and a pale box when
    /// checked.
    fn paint_flat_button(
        &self,
        cx: &mut PaintCx<'_>,
        index: usize,
        rect: Rect,
        metrics: &ThemeMetrics,
    ) {
        let s = cx.scheme;
        let colors = flat_colors(s);
        let button = &self.buttons[index];
        if button.is_gap() {
            let x = rect.x + (rect.width / 2).max(0);
            let y = rect.y + 3;
            let height = (rect.height - 6).max(1);
            cx.list()
                .fill_rect(Rect::new(x, y, 1, height), colors.separator);
            return;
        }
        let enabled = button.enabled && self.base.enabled;
        let hot = enabled && self.hot.is_some_and(|hit| hit.index == index);
        let held = self.pressed.filter(|pressed| pressed.index == index);
        let held_main = held.is_some_and(|pressed| !pressed.arrow) && hot;
        let held_arrow = held.is_some_and(|pressed| pressed.arrow) && hot;
        let pressed = held_main || held_arrow;
        let arrow_width = metrics.toolbar_arrow_width;
        let (main, arrow_rect) = if button.style == ToolButtonStyle::DropDown {
            (
                Rect::new(rect.x, rect.y, rect.width - arrow_width, rect.height),
                Some(Rect::new(
                    rect.right() - arrow_width,
                    rect.y,
                    arrow_width,
                    rect.height,
                )),
            )
        } else {
            (rect, None)
        };
        let face = if !enabled {
            None
        } else if pressed || (button.down && hot) {
            Some(colors.pressed)
        } else if button.down {
            Some(colors.checked)
        } else if hot {
            Some(colors.hot)
        } else {
            None
        };
        if let Some(fill) = face {
            let face = rect.inset(1);
            cx.list().fill_rect(face, fill);
            frame_rect(cx.list(), face, colors.hot_border);
        }
        if let Some(arrow_rect) = arrow_rect {
            let shift = i32::from(pressed);
            let origin = Point::new(
                arrow_rect.x + (arrow_rect.width - 5) / 2 + shift,
                arrow_rect.y + (arrow_rect.height - 3) / 2 + shift,
            );
            if enabled {
                cx.list().pattern(origin, &ARROW, colors.text);
            } else {
                cx.list()
                    .pattern(origin + Point::new(1, 1), &ARROW, s.button_highlight);
                cx.list().pattern(origin, &ARROW, s.button_shadow);
            }
        }

        // The content moves down-right while the button is held down; a checked button
        // does not move.
        let shift = Point::new(i32::from(pressed), i32::from(pressed));
        let image = button
            .image
            .and_then(|i| self.images.as_ref()?.get(i))
            .cloned();
        let size = self
            .images
            .as_ref()
            .map_or(Size::new(16, 16), ImageList::image_size);
        let captions = self.show_captions && !button.caption.is_empty();
        let has_image = image.is_some();
        let image_origin = if captions && self.list {
            Point::new(main.x + 3, main.y + (main.height - size.height) / 2)
        } else if captions {
            Point::new(main.x + (main.width - size.width) / 2, main.y + 3)
        } else {
            Point::new(
                main.x + (main.width - size.width) / 2,
                main.y + (main.height - size.height) / 2,
            )
        } + shift;
        if let Some(image) = &image {
            if enabled {
                cx.image(Rect::from_origin_size(image_origin, size), image);
            } else {
                cx.disabled_image(image_origin, image);
            }
        }
        if captions {
            let text = cx.measure(&button.caption, cx.ui_style());
            let origin = if self.list && has_image {
                Point::new(
                    image_origin.x + size.width + 4,
                    main.y + (main.height - text.height) / 2 + shift.y,
                )
            } else if has_image {
                Point::new(
                    main.x + (main.width - text.width) / 2 + shift.x,
                    image_origin.y + size.height + 1,
                )
            } else {
                Point::new(
                    main.x + (main.width - text.width) / 2 + shift.x,
                    main.y + (main.height - text.height) / 2 + shift.y,
                )
            };
            let color = if enabled {
                colors.text
            } else {
                colors.disabled
            };
            cx.text(origin, &button.caption, color, cx.ui_style(), None);
        }
    }

    fn paint_button(
        &self,
        cx: &mut PaintCx<'_>,
        index: usize,
        rect: Rect,
        metrics: &ThemeMetrics,
        command_bar: CommandBarStyle,
    ) {
        let s = cx.scheme;
        if command_bar.is_flat() && !self.button_faces {
            self.paint_flat_button(cx, index, rect, metrics);
            return;
        }
        let button = &self.buttons[index];
        match button.style {
            ToolButtonStyle::Separator | ToolButtonStyle::Divider => {
                let sep = Rect::new(
                    rect.x + (rect.width - 2).max(0) / 2,
                    rect.y + 2,
                    2,
                    (rect.height - 4).max(1),
                );
                if !cx.nine_slice_named("ToolBar.Separator.Normal", sep)
                    && (self.flat || button.style == ToolButtonStyle::Divider)
                {
                    // An etched line 3 px in, from 2 px below the top to 2 px above the
                    // bottom (measured on Windows 2000 Explorer).
                    let x = rect.x + (rect.width / 2 - 1);
                    let (y, h) = (rect.y + 2, rect.height - 4);
                    cx.list().fill_rect(Rect::new(x, y, 1, h), s.button_shadow);
                    cx.list()
                        .fill_rect(Rect::new(x + 1, y, 1, h), s.button_highlight);
                }
                return;
            }
            _ => {}
        }
        let enabled = button.enabled && self.base.enabled;
        let hot = enabled && self.hot.is_some_and(|h| h.index == index);
        let held = self.pressed.filter(|p| p.index == index);
        let held_main = held.is_some_and(|p| !p.arrow) && hot;
        let held_arrow = held.is_some_and(|p| p.arrow) && hot;
        let arrow_width = metrics.toolbar_arrow_width;
        let (main, arrow_rect) = if button.style == ToolButtonStyle::DropDown {
            (
                Rect::new(rect.x, rect.y, rect.width - arrow_width, rect.height),
                Some(Rect::new(
                    rect.right() - arrow_width,
                    rect.y,
                    arrow_width,
                    rect.height,
                )),
            )
        } else {
            (rect, None)
        };
        let sunken = held_main || button.down;
        let themed = cx.part_named("ToolBar.Button.Normal").is_some();
        if self.button_faces {
            let name = if !enabled {
                "Button.PushButton.Disabled"
            } else if held_main || button.down {
                "Button.PushButton.Pressed"
            } else if hot {
                "Button.PushButton.Hot"
            } else {
                "Button.PushButton.Normal"
            };
            if !cx.nine_slice_named(name, main) {
                crate::frame::paint_button_edge(cx.list(), main, sunken, s);
            }
        } else if themed {
            let name = if !enabled {
                "ToolBar.Button.Disabled"
            } else if held_main {
                "ToolBar.Button.Pressed"
            } else if button.down {
                "ToolBar.Button.Checked"
            } else if hot {
                "ToolBar.Button.Hot"
            } else {
                "ToolBar.Button.Normal"
            };
            if !self.flat || hot || sunken || button.down {
                cx.nine_slice_named(name, main);
            }
        } else if !self.flat || hot || sunken {
            self.paint_frame(cx, main, sunken, hot, button.down);
        }
        if let Some(arrow_rect) = arrow_rect {
            if themed {
                let name = if !enabled {
                    "ToolBar.Button.Disabled"
                } else if held_arrow {
                    "ToolBar.Button.Pressed"
                } else if hot {
                    "ToolBar.Button.Hot"
                } else {
                    "ToolBar.Button.Normal"
                };
                cx.nine_slice_named(name, arrow_rect);
                let arrow = Rect::new(
                    arrow_rect.x + (arrow_rect.width - 7) / 2,
                    arrow_rect.y + (arrow_rect.height - 4) / 2,
                    7,
                    4,
                );
                cx.nine_slice_named("ToolBar.DropdownArrow.Normal", arrow);
            } else {
                if !self.flat || hot || held_arrow {
                    self.paint_frame(cx, arrow_rect, held_arrow, hot, false);
                }
                let shift = i32::from(held_arrow);
                let origin = Point::new(
                    arrow_rect.x + (arrow_rect.width - 5) / 2 + shift,
                    arrow_rect.y + (arrow_rect.height - 3) / 2 + shift,
                );
                if enabled {
                    cx.list().pattern(origin, &ARROW, s.button_text);
                } else {
                    cx.list()
                        .pattern(origin + Point::new(1, 1), &ARROW, s.button_highlight);
                    cx.list().pattern(origin, &ARROW, s.button_shadow);
                }
            }
        }

        // The content moves down-right while the button is down.
        let shift = Point::new(i32::from(sunken), i32::from(sunken));
        let image = button
            .image
            .and_then(|i| self.images.as_ref()?.get(i))
            .cloned();
        let size = self
            .images
            .as_ref()
            .map_or(Size::new(16, 16), ImageList::image_size);
        let captions = self.show_captions && !button.caption.is_empty();
        let has_image = image.is_some();
        let image_origin = if captions && self.list {
            Point::new(main.x + 3, main.y + (main.height - size.height) / 2)
        } else if captions {
            Point::new(main.x + (main.width - size.width) / 2, main.y + 3)
        } else {
            Point::new(
                main.x + (main.width - size.width) / 2,
                main.y + (main.height - size.height) / 2,
            )
        } + shift;
        if let Some(image) = &image {
            if enabled {
                cx.image(Rect::from_origin_size(image_origin, size), image);
            } else {
                cx.disabled_image(image_origin, image);
            }
        }
        if captions {
            let text = cx.measure(&button.caption, cx.ui_style());
            let origin = if self.list && has_image {
                Point::new(
                    image_origin.x + size.width + 4,
                    main.y + (main.height - text.height) / 2 + shift.y,
                )
            } else if has_image {
                Point::new(
                    main.x + (main.width - text.width) / 2 + shift.x,
                    image_origin.y + size.height + 1,
                )
            } else {
                Point::new(
                    main.x + (main.width - text.width) / 2 + shift.x,
                    main.y + (main.height - text.height) / 2 + shift.y,
                )
            };
            let caption = button.caption.clone();
            if themed {
                let color = if enabled {
                    cx.text_color_named("ToolBar.Button.Normal", s.button_text)
                } else {
                    s.gray_text
                };
                cx.text(origin, &caption, color, cx.ui_style(), None);
            } else {
                cx.caption_text(origin, &caption, s.button_text, enabled, None);
            }
        }
    }
}

impl<M: 'static> Default for ToolBar<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for ToolBar<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::ToolBar,
            name: self
                .band_caption
                .clone()
                .or_else(|| self.band_id.clone())
                .unwrap_or_default(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn accessible_children(&self, cx: &AccessibilityCx<'_>) -> Vec<AccessibleChild> {
        let layout = self.overflow_layout(
            self.base.size().width,
            cx.font,
            cx.style,
            cx.metrics,
            cx.command_bar,
        );
        let mut out = Vec::new();
        for (index, button) in self.buttons.iter().enumerate() {
            if button.is_gap() || !button.visible {
                continue;
            }
            let Some(rect) = layout.rects.get(index).and_then(|r| *r) else {
                continue;
            };
            let name = if button.caption.is_empty() {
                button.hint.clone()
            } else {
                button.caption.clone()
            };
            out.push(AccessibleChild {
                role: if button.style == ToolButtonStyle::Check {
                    Role::CheckBox
                } else {
                    Role::Button
                },
                name,
                value: None,
                checked: (button.style == ToolButtonStyle::Check).then_some(if button.down {
                    crate::widgets::CheckState::Checked
                } else {
                    crate::widgets::CheckState::Unchecked
                }),
                selected: None,
                expanded: None,
                disabled: !button.enabled,
                bounds: rect,
                id: index as u64,
            });
        }
        out
    }

    fn a11y_click(&mut self, id: u64, cx: &mut EventCx<'_, M>) -> bool {
        let index = id as usize;
        let Some(button) = self.buttons.get(index) else {
            return false;
        };
        if button.is_gap() || !button.visible || !button.enabled {
            return false;
        }
        self.click(index, cx);
        true
    }

    /// The band grip, for an accessibility tree that can show more than one node per
    /// widget (the current one exposes only the toolbar).
    fn wants_all_buttons(&self) -> bool {
        self.band_id.is_some()
    }

    fn popup_closed(&mut self, cx: &mut EventCx<'_, M>) {
        if self.chevron_pressed {
            self.chevron_pressed = false;
            cx.request_redraw();
        }
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        if command == CUSTOMIZE_COMMAND {
            if self.band_id.is_some() {
                cx.notify = Some(Notify::Band(BandEvent::Customize));
            }
            return;
        }
        if command >= 0x1000 {
            let index = (command - 0x1000) as usize;
            if let Some(button) = self.buttons.get(index) {
                let visible = !button.visible;
                self.set_visible_user(index, visible, cx);
            }
            return;
        }
        let layout = self.overflow_layout(
            self.base.size().width,
            cx.font(),
            cx.style,
            &cx.metrics,
            cx.command_bar_style,
        );
        if let Some(&index) = layout.hidden.get(command as usize) {
            self.click(index, cx);
        }
    }

    /// A button's hint, or the toolbar's own when it has one.
    fn hint_at(
        &self,
        point: Point,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        command_bar: CommandBarStyle,
    ) -> Option<&str> {
        let layout =
            self.overflow_layout(self.base.size().width, font, style, metrics, command_bar);
        layout
            .rects
            .iter()
            .enumerate()
            .find_map(|(index, rect)| rect.filter(|rect| rect.contains(point)).map(|_| index))
            .and_then(|index| {
                let hint = &self.buttons[index].hint;
                (!hint.is_empty()).then_some(hint.as_str())
            })
            .or_else(|| {
                let hint = &self.base.hint;
                (!hint.is_empty()).then_some(hint.as_str())
            })
    }

    fn tooltip_part_at(
        &self,
        point: Point,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        command_bar: CommandBarStyle,
    ) -> Option<Rect> {
        let layout =
            self.overflow_layout(self.base.size().width, font, style, metrics, command_bar);
        layout
            .rects
            .iter()
            .flatten()
            .find(|rect| rect.contains(point))
            .copied()
    }

    /// As tall as the buttons, with the border and margins (29 px for 22 px buttons).
    fn preferred_size(&self, font: Option<&Font>, style: TextStyle) -> Option<Size> {
        let metrics = ThemeMetrics::default();
        let (height, _) = self.button_metrics(font, style, &metrics);
        Some(Size::new(
            self.base.bounds.width,
            self.top(&metrics) + height + 3,
        ))
    }

    fn preferred_size_themed(
        &self,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<Size> {
        let (height, widths) = self.button_metrics(font, style, metrics);
        let width = if self.band_id.is_some() {
            (if self.flat {
                command_bar::GRIP_WIDTH
            } else {
                0
            }) + self
                .buttons
                .iter()
                .zip(widths)
                .filter(|(button, _)| button.visible)
                .map(|(_, width)| width)
                .sum::<i32>()
        } else {
            self.base.bounds.width
        };
        Some(Size::new(width, self.top(metrics) + height + 3))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let rect = cx.rect;
        let command_bar = cx.command_bar_style;
        if self.transparent {
            // Nothing: the dialog face behind the buttons is the background.
        } else if command_bar.is_flat() {
            let colors = flat_colors(s);
            cx.list().fill_rect(rect, colors.bar);
            cx.list().fill_rect(
                Rect::new(rect.x, rect.bottom() - 1, rect.width, 1),
                colors.separator,
            );
            self.paint_grip(cx, rect, &colors);
        } else if !cx.nine_slice_named("ToolBar.Background.Normal", rect) {
            cx.list().fill_rect(rect, s.button_face);
            // The etched line along the top.
            cx.list()
                .fill_rect(Rect::new(rect.x, rect.y, rect.width, 1), s.button_shadow);
            cx.list().fill_rect(
                Rect::new(rect.x, rect.y + 1, rect.width, 1),
                s.button_highlight,
            );
        }
        cx.list().push_clip(rect);
        let origin = rect.origin();
        let overflow = self.overflow_layout(
            rect.width,
            cx.text.font,
            cx.ui_style(),
            &metrics,
            command_bar,
        );
        if !command_bar.is_flat()
            && self.band_id.is_some()
            && (self.grip_hot || self.band_drag.is_some_and(|drag| drag.moved))
        {
            self.paint_classic_grip(cx, rect, &metrics);
        }
        for (index, r) in overflow.rects.iter().enumerate() {
            if let Some(r) = r {
                self.paint_button(cx, index, r.translate(origin), &metrics, command_bar);
            }
        }
        if let Some(chevron) = overflow.chevron {
            self.paint_chevron(cx, chevron.translate(origin), &metrics, command_bar);
        }
        cx.list().pop_clip();
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let font = cx.font();
        let metrics = cx.metrics;
        let command_bar = cx.command_bar_style;
        if event.button == crate::input::MouseButton::Right {
            if event.kind == PointerKind::Down && event.inside && self.band_id.is_some() {
                cx.notify = Some(Notify::Band(BandEvent::ContextMenu {
                    point: event.position,
                }));
            }
            return;
        }
        let width = self.base.size().width;
        let overflow = self.overflow_layout(width, font, cx.style, &metrics, command_bar);
        let grip = if event.inside && self.band_id.is_some() {
            let grip_width = if command_bar.is_flat() {
                command_bar::GRIP_WIDTH
            } else {
                CLASSIC_GRIP_WIDTH
            };
            Rect::new(0, self.top(&metrics), grip_width, self.base.size().height)
                .contains(event.position)
        } else {
            false
        };
        let chevron = event.inside
            && overflow
                .chevron
                .is_some_and(|rect| rect.contains(event.position));
        if grip != self.grip_hot || chevron != self.chevron_hot {
            self.grip_hot = grip;
            self.chevron_hot = chevron;
            cx.request_redraw();
        }
        let hit = if event.inside && !grip && !chevron {
            self.hit(event.position, font, cx.style, &metrics, command_bar)
        } else {
            None
        };
        let hot = hit;
        if hot != self.hot {
            self.hot = hot;
            cx.request_redraw();
        }
        match event.kind {
            PointerKind::Down => {
                if grip {
                    if event.clicks >= 2 {
                        cx.notify = Some(Notify::Band(BandEvent::DoubleClick));
                        return;
                    }
                    self.band_drag = Some(BandDrag {
                        start: event.position,
                        moved: false,
                        clicks: event.clicks,
                    });
                    cx.notify = Some(Notify::Band(BandEvent::Drag {
                        phase: BandDragPhase::Start,
                        point: event.position,
                        clicks: event.clicks,
                    }));
                    cx.request_redraw();
                    return;
                }
                if chevron {
                    self.chevron_pressed = true;
                    if let Some(anchor) = overflow.chevron {
                        self.open_overflow(anchor, cx);
                    }
                    cx.request_redraw();
                    return;
                }
                let Some(hit) = hit else {
                    return;
                };
                if hit.arrow {
                    // The arrow part drops the menu down at once, from the button's
                    // bottom-left corner.
                    let rect = overflow.rects[hit.index].unwrap_or_default();
                    if let Some(menu) = self.buttons[hit.index].menu.clone() {
                        self.pressed = None;
                        self.hot = None;
                        cx.popup_menu(menu, Point::new(rect.x, rect.bottom()));
                    }
                } else {
                    self.pressed = Some(hit);
                }
                cx.request_redraw();
            }
            PointerKind::Up => {
                self.chevron_pressed = false;
                if let Some(drag) = self.band_drag.take() {
                    cx.notify = Some(Notify::Band(BandEvent::Drag {
                        phase: BandDragPhase::End,
                        point: event.position,
                        clicks: drag.clicks,
                    }));
                    cx.request_redraw();
                    return;
                }
                if let Some(pressed) = self.pressed.take() {
                    if hot.is_some_and(|h| h.index == pressed.index) {
                        self.click(pressed.index, cx);
                    }
                    cx.request_redraw();
                }
            }
            PointerKind::Leave => {
                if let Some(drag) = self.band_drag.as_mut() {
                    if !drag.moved && event.position != drag.start {
                        drag.moved = true;
                    }
                    cx.notify = Some(Notify::Band(BandEvent::Drag {
                        phase: BandDragPhase::Move,
                        point: event.position,
                        clicks: drag.clicks,
                    }));
                } else if self.pressed.is_none() && self.hot.take().is_some() {
                    cx.request_redraw();
                }
            }
            PointerKind::Enter | PointerKind::Move => {
                if let Some(drag) = self.band_drag.as_mut() {
                    if !drag.moved && (event.position.x - drag.start.x).abs() > 3
                        || (event.position.y - drag.start.y).abs() > 3
                    {
                        drag.moved = true;
                    }
                    if drag.moved {
                        cx.notify = Some(Notify::Band(BandEvent::Drag {
                            phase: BandDragPhase::Move,
                            point: event.position,
                            clicks: drag.clicks,
                        }));
                    }
                }
            }
        }
    }
}

impl<M: 'static> Widget<M> for ToolBar<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> ToolBar<u8> {
        ToolBar::new()
            .button(ToolButton::new("New"))
            .button(ToolButton::separator())
            .button(ToolButton::check("Bold"))
            .button(ToolButton::check("Left").grouped(true).down(true))
            .button(ToolButton::check("Center").grouped(true))
            .button(ToolButton::drop_down("Views", Menu::new()))
    }

    #[test]
    fn buttons_line_up_with_separators_and_arrows() {
        let rects = bar().layout(
            None,
            TextStyle::default(),
            &ThemeMetrics::default(),
            CommandBarStyle::Native,
        );
        assert_eq!(rects[0], Rect::new(0, 4, 23, 22));
        assert_eq!(rects[1].width, 8);
        assert_eq!(rects[2].x, 31);
        assert_eq!(rects[5].width, 23 + 11);
        assert_eq!(
            bar().flat(true).layout(
                None,
                TextStyle::default(),
                &ThemeMetrics::default(),
                CommandBarStyle::Native,
            )[0]
            .y,
            2
        );
        assert_eq!(
            WidgetImpl::<u8>::preferred_size(&bar(), None, TextStyle::default()),
            Some(Size::new(150, 29))
        );
        // A flat command bar reserves the gripper at the left.
        assert_eq!(
            bar().layout(
                None,
                TextStyle::default(),
                &ThemeMetrics::default(),
                CommandBarStyle::Flat,
            )[0]
            .x,
            command_bar::GRIP_WIDTH
        );
    }

    #[test]
    fn text_only_list_buttons_do_not_reserve_an_image_slot() {
        let bar = ToolBar::<u8>::new()
            .show_captions(true)
            .list(true)
            .button(ToolButton::new("Classic"))
            .button(ToolButton::new("XP"));
        let style = TextStyle::default();
        let widths: Vec<i32> = bar
            .layout(
                None,
                style,
                &ThemeMetrics::default(),
                CommandBarStyle::Native,
            )
            .into_iter()
            .map(|rect| rect.width)
            .collect();
        assert_eq!(
            widths,
            [
                crate::text::measure(None, "Classic", style).width + 8,
                crate::text::measure(None, "XP", style).width + 8,
            ]
        );
    }

    #[test]
    fn always_drawn_button_faces_are_opt_in() {
        assert!(!bar().button_faces);
        assert!(bar().button_faces(true).button_faces);
    }

    #[test]
    fn grouped_buttons_keep_one_down() {
        let mut bar = bar();
        let mut queue = std::collections::VecDeque::new();
        let mut cx = EventCx::new(&mut queue);
        bar.click(4, &mut cx);
        assert!(!bar.is_down(3) && bar.is_down(4));
        bar.click(4, &mut cx);
        assert!(bar.is_down(4), "the down button of a group stays down");
        bar.click(2, &mut cx);
        bar.click(2, &mut cx);
        assert!(!bar.is_down(2), "a lone check button toggles");
    }
}
