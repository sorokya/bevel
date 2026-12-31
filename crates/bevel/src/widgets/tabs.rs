//! Tabs (comctl32's `SysTabControl32`, VCL's `TTabControl`, `TPageControl` and
//! `TTabSheet`).
//!
//! Measured on the Windows 98 Display Properties dialog: 18 px tabs starting 2 px in,
//! as wide as their text plus 12, with rounded corners; the selected tab 2 px taller and
//! 2 px wider on each side, merged with the page below it; and the page's 2 px raised edge.

use crate::{
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent},
    paint::PaintCx,
    scroll::{LEFT, RIGHT, arrow_button},
    text::{Font, TextStyle, mnemonic_char, parse_mnemonic},
    theme::ThemeMetrics,
    widget::{
        AccessibilityCx, Accessible, AccessibleChild, Align, Base, Container, EventCx, Notify,
        PointerEvent, PointerKind, Role, Wants, Widget, common_widget_methods, sealed::WidgetImpl,
    },
};

/// The row of tabs and the page frame.
#[derive(Debug, Default)]
pub(crate) struct TabStrip {
    pub captions: Vec<String>,
    pub active: usize,
    /// The first tab shown, when they don't all fit.
    pub(crate) first: usize,
    pub focused: bool,
    /// The tab under the pointer, for the XP hot look.
    pub(crate) hovered: Option<usize>,
}

impl TabStrip {
    pub(crate) fn width(
        caption: &str,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> i32 {
        let (text, _) = parse_mnemonic(caption);
        crate::text::measure(font, &text, style).width + 2 * metrics.tab_pad
    }

    /// Whether the tabs need the scroll arrows in a control `width` wide.
    pub(crate) fn overflows(
        &self,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> bool {
        let total: i32 = self
            .captions
            .iter()
            .map(|c| Self::width(c, font, style, metrics))
            .sum();
        total > width - 2 * metrics.tab_top
    }

    pub(crate) fn arrows(width: i32, metrics: &ThemeMetrics) -> Rect {
        let arrow = metrics.tab_scroll_arrow;
        Rect::new(width - 2 * arrow, 0, 2 * arrow, arrow)
    }

    /// The unselected rectangle of each shown tab: `(index, rect)`.
    pub(crate) fn rects(
        &self,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Vec<(usize, Rect)> {
        let mut x = metrics.tab_top;
        let limit = if self.overflows(width, font, style, metrics) {
            width - 2 * metrics.tab_scroll_arrow
        } else {
            width
        };
        let mut out = Vec::new();
        for (i, caption) in self.captions.iter().enumerate().skip(self.first) {
            let w = Self::width(caption, font, style, metrics);
            if x >= limit {
                break;
            }
            out.push((i, Rect::new(x, metrics.tab_top, w, metrics.tab_height)));
            x += w;
        }
        out
    }

    /// The selected tab grows 2 px up and to each side.
    pub(crate) fn selected_rect(rect: Rect, metrics: &ThemeMetrics) -> Rect {
        Rect::new(
            rect.x - 2,
            rect.y - metrics.tab_top,
            rect.width + 4,
            rect.height + metrics.tab_top,
        )
    }

    pub(crate) fn tab_at(
        &self,
        point: Point,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<usize> {
        let rects = self.rects(width, font, style, metrics);
        // The selected tab is on top of its neighbors.
        if let Some((i, r)) = rects.iter().find(|(i, _)| *i == self.active)
            && Self::selected_rect(*r, metrics).contains(point)
        {
            return Some(*i);
        }
        rects
            .iter()
            .find(|(_, r)| r.contains(point))
            .map(|(i, _)| *i)
    }

    /// Makes `index` the active tab, scrolling the row to show it. Returns whether it
    /// changed.
    pub fn select(
        &mut self,
        index: usize,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> bool {
        if index >= self.captions.len() || index == self.active {
            return false;
        }
        self.active = index;
        self.reveal(width, font, style, metrics);
        true
    }

    pub(crate) fn reveal(
        &mut self,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) {
        if self.active < self.first {
            self.first = self.active;
        }
        while self.first < self.active
            && !self
                .rects(width, font, style, metrics)
                .iter()
                .any(|(i, r)| {
                    *i == self.active && r.right() <= width - 2 * metrics.tab_scroll_arrow
                })
        {
            self.first += 1;
        }
    }

    /// The area inside the page frame where pages go (VCL's `DisplayRect` plus 2 at the
    /// top).
    fn accessible_children(
        &self,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Vec<AccessibleChild> {
        self.rects(width, font, style, metrics)
            .into_iter()
            .map(|(index, rect)| {
                let caption = &self.captions[index];
                AccessibleChild {
                    role: Role::Tab,
                    name: parse_mnemonic(caption).0,
                    value: None,
                    checked: None,
                    selected: Some(index == self.active),
                    expanded: None,
                    disabled: false,
                    bounds: rect,
                    id: index as u64,
                }
            })
            .collect()
    }

    pub fn page_area(size: Size, metrics: &ThemeMetrics) -> Rect {
        let page_top = metrics.tab_top + metrics.tab_height;
        let inset = metrics.tab_page_inset;
        Rect::new(
            inset,
            page_top + inset,
            size.width - 2 * inset,
            size.height - page_top - 2 * inset,
        )
    }

    /// A press on the tabs or the arrows: returns the tab to select.
    pub(crate) fn pointer(
        &mut self,
        point: Point,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<usize> {
        if self.overflows(width, font, style, metrics)
            && Self::arrows(width, metrics).contains(point)
        {
            let arrow = metrics.tab_scroll_arrow;
            if point.x < width - arrow {
                self.first = self.first.saturating_sub(1);
            } else if self
                .rects(width, font, style, metrics)
                .last()
                .is_some_and(|(i, r)| *i + 1 < self.captions.len() || r.right() > width - 2 * arrow)
            {
                self.first += 1;
            }
            return None;
        }
        self.tab_at(point, width, font, style, metrics)
    }

    /// Tracks the tab under the pointer. Returns whether the hot tab changed.
    pub(crate) fn hover(
        &mut self,
        point: Point,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        inside: bool,
    ) -> bool {
        let hovered = if inside {
            self.tab_at(point, width, font, style, metrics)
        } else {
            None
        };
        if hovered != self.hovered {
            self.hovered = hovered;
            true
        } else {
            false
        }
    }

    /// The keys of a focused tab control: Left/Up and Right/Down, no wrapping.
    pub(crate) fn key(&self, event: &KeyEvent) -> Option<usize> {
        let plain = !event.modifiers.ctrl && !event.modifiers.alt;
        if !event.pressed || !plain || self.captions.is_empty() {
            return None;
        }
        match event.key {
            Key::Left | Key::Up => self.active.checked_sub(1),
            Key::Right | Key::Down => {
                (self.active + 1 < self.captions.len()).then_some(self.active + 1)
            }
            _ => None,
        }
    }

    /// Ctrl+Tab and Ctrl+Shift+Tab: the next or previous tab, wrapping.
    pub(crate) fn cycle(&self, event: &KeyEvent) -> Option<usize> {
        let m = event.modifiers;
        if !event.pressed || event.key != Key::Tab || !m.ctrl || m.alt || self.captions.is_empty() {
            return None;
        }
        let n = self.captions.len();
        Some(if m.shift {
            (self.active + n - 1) % n
        } else {
            (self.active + 1) % n
        })
    }

    pub(crate) fn accelerator(&self, c: char) -> Option<usize> {
        let c = c.to_lowercase().next()?;
        self.captions
            .iter()
            .position(|caption| mnemonic_char(caption) == Some(c))
    }

    fn part_name(index: usize, count: usize, state: &str) -> &'static str {
        let last = count.saturating_sub(1);
        match (index == 0, index == last) {
            (true, true) => match state {
                "Hot" => "Tab.TabItemFirst.Hot",
                "Selected" => "Tab.TabItemFirst.Selected",
                _ => "Tab.TabItemFirst.Normal",
            },
            (true, false) => match state {
                "Hot" => "Tab.TabItemFirst.Hot",
                "Selected" => "Tab.TabItemFirst.Selected",
                _ => "Tab.TabItemFirst.Normal",
            },
            (false, true) => match state {
                "Hot" => "Tab.TabItemLast.Hot",
                "Selected" => "Tab.TabItemLast.Selected",
                _ => "Tab.TabItemLast.Normal",
            },
            (false, false) => match state {
                "Hot" => "Tab.TabItem.Hot",
                "Selected" => "Tab.TabItem.Selected",
                _ => "Tab.TabItem.Normal",
            },
        }
    }

    pub(crate) fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect, enabled: bool) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let font = cx.text.font;
        cx.list().fill_rect(rect, s.button_face);
        let themed = cx.part_named("Tab.TabItem.Normal").is_some();
        // The themed page frame starts on the tabs' bottom border so the two share a
        // row; Classic keeps its measured one-row gap.
        let page_top = metrics.tab_top + metrics.tab_height - i32::from(themed);
        let page = Rect::new(
            rect.x,
            rect.y + page_top,
            rect.width,
            rect.height - page_top,
        );
        // XP's page body is a white-to-face vertical ramp drawn in code: the atlas cannot
        // stretch a ramp over a page of any height without banding, so the two measured end
        // colours come from the scheme and the 1 px frame plus the 2 px right/bottom 3D
        // shadow remain the `Tab.Pane.Normal` part. Themes without the role keep the part's
        // flat face (Vista).
        if let (Some(top), Some(bottom)) = (
            cx.role_color("tab_pane_face"),
            cx.role_color("tab_pane_bottom"),
        ) {
            let body = Rect::new(page.x + 1, page.y + 1, page.width - 4, page.height - 4);
            if body.width > 0 && body.height > 0 {
                cx.list().fill_gradient_v(body, top, bottom);
            }
        }
        if !cx.nine_slice_named("Tab.Pane.Normal", page) && !themed {
            crate::frame::paint_button_edge(cx.list(), page, false, s);
        }
        let overflow = self.overflows(rect.width, font, cx.ui_style(), &metrics);
        let clip = if overflow {
            Rect::new(
                rect.x,
                rect.y,
                rect.width - 2 * metrics.tab_scroll_arrow,
                rect.height,
            )
        } else {
            rect
        };
        cx.list().push_clip(clip);
        let rects = self.rects(rect.width, font, cx.ui_style(), &metrics);
        let mut selected = None;
        for (i, r) in &rects {
            let r = r.translate(rect.origin());
            if *i == self.active {
                selected = Some((*i, Self::selected_rect(r, &metrics)));
                continue;
            }
            self.paint_tab(cx, *i, r, false, enabled, &metrics);
        }
        if let Some((i, r)) = selected {
            self.paint_tab(cx, i, r, true, enabled, &metrics);
            if !themed && r.x <= rect.x {
                // The first tab doesn't break the page's left edge.
                let edge = Rect::new(rect.x, r.bottom(), 1, 2);
                cx.list().fill_rect(edge, s.button_highlight);
                cx.list()
                    .fill_rect(Rect::new(rect.x + 1, r.bottom() + 1, 1, 1), s.button_light);
            }
        }
        cx.list().pop_clip();
        if overflow {
            let arrows = Self::arrows(rect.width, &metrics).translate(rect.origin());
            let arrow = metrics.tab_scroll_arrow;
            let (left, right) = (
                Rect::new(arrows.x, arrows.y, arrow, arrow),
                Rect::new(arrows.x + arrow, arrows.y, arrow, arrow),
            );
            let more = rects.last().is_some_and(|(i, r)| {
                *i + 1 < self.captions.len() || r.right() > rect.width - 2 * arrow
            });
            arrow_button(cx, left, &LEFT, false, self.first > 0);
            arrow_button(cx, right, &RIGHT, false, more);
        }
    }

    /// One tab: the theme's part, or the measured Classic pixel map (highlight on the left
    /// and top, light inside them, shadow and dark shadow on the right).
    pub(crate) fn paint_tab(
        &self,
        cx: &mut PaintCx<'_>,
        index: usize,
        r: Rect,
        selected: bool,
        enabled: bool,
        metrics: &ThemeMetrics,
    ) {
        let s = cx.scheme;
        let state = if selected {
            "Selected"
        } else if self.hovered == Some(index) {
            "Hot"
        } else {
            "Normal"
        };
        let name = Self::part_name(index, self.captions.len(), state);
        let themed = cx.nine_slice_named(name, r);
        let (text, underline) = parse_mnemonic(&self.captions[index]);
        if themed {
            let margins = cx.content_margins_named(name);
            let width = cx.measure(&text, cx.ui_style()).width;
            let x = if margins.left > 0 {
                r.x + margins.left
            } else {
                r.x + (r.width - width) / 2
            };
            let y = r.y + margins.top;
            let color = if enabled {
                cx.text_color_named(name, s.button_text)
            } else {
                s.gray_text
            };
            cx.text(Point::new(x, y), &text, color, cx.ui_style(), underline);
            if selected && self.focused {
                cx.focus_rect(r.inset(3));
            }
            return;
        }
        let list = cx.list();
        // A selected tab erases the page's top edge (2 rows) under it; its sides go down
        // over the first of them.
        let (fill, bottom) = if selected {
            (r.bottom() + 2, r.bottom() + 1)
        } else {
            (r.bottom(), r.bottom())
        };
        let side = bottom - r.y - 2;
        list.fill_rect(Rect::new(r.x, r.y, r.width, fill - r.y), s.button_face);
        list.fill_rect(Rect::new(r.x + 2, r.y, r.width - 4, 1), s.button_highlight);
        list.fill_rect(Rect::new(r.x + 1, r.y + 1, 1, 1), s.button_highlight);
        list.fill_rect(Rect::new(r.x + 2, r.y + 1, r.width - 4, 1), s.button_light);
        list.fill_rect(Rect::new(r.x, r.y + 2, 1, side), s.button_highlight);
        list.fill_rect(Rect::new(r.x + 1, r.y + 2, 1, side), s.button_light);
        list.fill_rect(
            Rect::new(r.right() - 2, r.y + 1, 1, 1),
            s.button_dark_shadow,
        );
        list.fill_rect(Rect::new(r.right() - 2, r.y + 2, 1, side), s.button_shadow);
        list.fill_rect(
            Rect::new(r.right() - 1, r.y + 2, 1, side),
            s.button_dark_shadow,
        );
        let width = cx.measure(&text, cx.ui_style()).width;
        // Centered, with the cap height 5 px below the tab's top (selected or not).
        let origin = Point::new(r.x + (r.width - width) / 2, r.y + 3);
        let color = s.button_text;
        cx.caption_text(origin, &text, color, enabled, underline);
        if selected && self.focused {
            cx.focus_rect(r.inset(3));
        }
        let _ = metrics;
    }
}

/// A row of tabs over a frame, without pages (VCL's `TTabControl`): the app shows what
/// belongs to the selected tab. Widgets added to it sit inside the frame.
pub struct TabControl<M> {
    base: Base,
    strip: TabStrip,
    on_change: Option<Box<dyn Fn(usize) -> M>>,
}

impl<M> std::fmt::Debug for TabControl<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TabControl")
            .field("base", &self.base)
            .field("tabs", &self.strip.captions)
            .field("active", &self.strip.active)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> TabControl<M> {
    /// A 289×193 tab control (VCL's default size).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{TabControl, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let tabs = ui.form().add(TabControl::new().tabs(["One", "Two"]));
    /// ui[tabs].set_selected_index(1);
    /// # }
    /// ```
    pub fn new() -> Self {
        Self {
            base: Base::with_size(289, 193),
            strip: TabStrip::default(),
            on_change: None,
        }
    }

    common_widget_methods!();

    /// The tabs' captions; `&` marks the accelerator letter.
    pub fn tabs<S: Into<String>>(mut self, tabs: impl IntoIterator<Item = S>) -> Self {
        self.strip.captions = tabs.into_iter().map(Into::into).collect();
        self
    }

    /// Sends `message(tab)` when the user selects a tab.
    pub fn on_change(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// The selected tab's index.
    pub fn selected_index(&self) -> usize {
        self.strip.active
    }

    /// Selects a tab without sending a message.
    pub fn set_selected_index(&mut self, index: usize) {
        if index < self.strip.captions.len() {
            self.strip.active = index;
            self.strip.first = self.strip.first.min(index);
        }
    }

    /// Replaces the tab captions without sending a message.
    pub fn set_tabs<S: Into<String>>(&mut self, tabs: impl IntoIterator<Item = S>) {
        self.strip.captions = tabs.into_iter().map(Into::into).collect();
        self.strip.active = self
            .strip
            .active
            .min(self.strip.captions.len().saturating_sub(1));
        self.strip.first = 0;
    }

    fn change(&mut self, index: usize, cx: &mut EventCx<'_, M>) {
        if self.strip.select(
            index,
            self.base.size().width,
            cx.font(),
            cx.style,
            &cx.metrics,
        ) && let Some(message) = &self.on_change
        {
            cx.emit(message(index));
        }
        cx.request_redraw();
    }
}

impl<M: 'static> Default for TabControl<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> Container for TabControl<M> {}

impl<M: 'static> WidgetImpl<M> for TabControl<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Tabs,
            name: String::new(),
            value: self
                .strip
                .captions
                .get(self.strip.active)
                .map(|c| parse_mnemonic(c).0),
            checked: None,
            description: None,
        }
    }

    fn accessible_children(&self, cx: &AccessibilityCx<'_>) -> Vec<AccessibleChild> {
        self.strip
            .accessible_children(self.base.size().width, cx.font, cx.style, cx.metrics)
    }

    fn a11y_click(&mut self, id: u64, cx: &mut EventCx<'_, M>) -> bool {
        let index = id as usize;
        if index >= self.strip.captions.len() {
            return false;
        }
        self.change(index, cx);
        true
    }

    fn is_container(&self) -> bool {
        true
    }

    fn focusable(&self) -> bool {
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

    fn align_rect(&self, size: Size, _font: Option<&Font>, _style: TextStyle) -> Rect {
        TabStrip::page_area(size, &ThemeMetrics::default())
    }

    fn align_rect_themed(
        &self,
        size: Size,
        _font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Rect {
        TabStrip::page_area(size, metrics)
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        self.strip.paint(cx, rect, self.base.enabled);
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let hot = self.strip.hover(
            event.position,
            self.base.size().width,
            cx.font(),
            cx.style,
            &metrics,
            event.inside,
        );
        if event.kind == PointerKind::Down
            && let Some(index) = self.strip.pointer(
                event.position,
                self.base.size().width,
                cx.font(),
                cx.style,
                &metrics,
            )
        {
            self.change(index, cx);
        }
        if hot {
            cx.request_redraw();
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        match self.strip.key(event) {
            Some(index) => {
                self.change(index, cx);
                true
            }
            None => false,
        }
    }

    fn dialog_char(&mut self, c: char, cx: &mut EventCx<'_, M>) -> bool {
        match self.strip.accelerator(c) {
            Some(index) => {
                self.change(index, cx);
                cx.notify = Some(Notify::Focus);
                true
            }
            None => false,
        }
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.strip.focused = focused;
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for TabControl<M> {}

/// One page of a [`PageControl`] (VCL's `TTabSheet`): a container whose caption is its
/// tab's. Add it to the page control, and widgets to it.
#[derive(Debug)]
pub struct TabSheet {
    base: Base,
    caption: String,
}

impl TabSheet {
    /// A sheet whose tab reads `caption`; `&` marks its accelerator.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{PageControl, TabSheet, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let pages = ui.form().add(PageControl::new());
    /// ui.form().add_to(pages, TabSheet::new("&General"));
    /// # }
    /// ```
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            base: Base {
                align: Align::Client,
                ..Base::default()
            },
            caption: caption.into(),
        }
    }

    common_widget_methods!();

    /// The sheet's tab caption.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Sets the sheet's tab caption.
    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }
}

impl Container for TabSheet {}

impl<M> WidgetImpl<M> for TabSheet {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Panel,
            name: parse_mnemonic(&self.caption).0,
            value: None,
            checked: None,
            description: None,
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn tab_caption(&self) -> Option<String> {
        Some(self.caption.clone())
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let face = cx.scheme.button_face;
        let rect = cx.rect;
        cx.list().fill_rect(rect, face);
    }
}

impl<M> Widget<M> for TabSheet {}

/// Tabs with a page under each (VCL's `TPageControl`): add [`TabSheet`]s to it, and the
/// selected tab's sheet shows. Ctrl+Tab and Ctrl+Shift+Tab move between pages from
/// anywhere inside it.
pub struct PageControl<M> {
    base: Base,
    strip: TabStrip,
    on_change: Option<Box<dyn Fn(usize) -> M>>,
    /// Whether Ctrl+Tab and Ctrl+Shift+Tab switch this control's pages.
    ctrl_tab_pages: bool,
    /// A page change made by the app, for the UI to show.
    pending: bool,
}

impl<M> std::fmt::Debug for PageControl<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PageControl")
            .field("base", &self.base)
            .field("tabs", &self.strip.captions)
            .field("active", &self.strip.active)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> PageControl<M> {
    /// A 289×193 page control (VCL's default size).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{PageControl, TabSheet, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let pages = ui.form().add(PageControl::new());
    /// ui.form().add_to(pages, TabSheet::new("&General"));
    /// ui.form().add_to(pages, TabSheet::new("&Details"));
    /// # }
    /// ```
    pub fn new() -> Self {
        Self {
            base: Base::with_size(289, 193),
            strip: TabStrip::default(),
            on_change: None,
            ctrl_tab_pages: true,
            pending: false,
        }
    }

    common_widget_methods!();

    /// Chooses whether Ctrl+Tab and Ctrl+Shift+Tab switch pages from inside this control
    /// (on by default). Turn it off in a docked editor whose Ctrl+Tab switches documents.
    pub fn ctrl_tab_pages(mut self, on: bool) -> Self {
        self.ctrl_tab_pages = on;
        self
    }

    /// Sets whether Ctrl+Tab switches pages without a builder.
    pub fn set_ctrl_tab_pages(&mut self, on: bool) {
        self.ctrl_tab_pages = on;
    }

    /// Sends `message(page)` when the user selects a page.
    pub fn on_change(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// The index of the page shown (VCL's `ActivePageIndex`).
    pub fn selected_index(&self) -> usize {
        self.strip.active
    }

    /// Shows page `index`, without sending a message.
    pub fn set_selected_index(&mut self, index: usize) {
        self.strip.active = index;
        self.strip.first = self.strip.first.min(index);
        self.pending = true;
    }

    /// How many pages (tab sheets) the control has.
    pub fn page_count(&self) -> usize {
        self.strip.captions.len()
    }

    /// Selects a page as the user did; `focus` moves the focus into it (Ctrl+Tab).
    fn change(&mut self, index: usize, focus: bool, cx: &mut EventCx<'_, M>) {
        if self.strip.select(
            index,
            self.base.size().width,
            cx.font(),
            cx.style,
            &cx.metrics,
        ) && let Some(message) = &self.on_change
        {
            cx.emit(message(index));
        }
        cx.notify = Some(if focus {
            Notify::PageFocus
        } else {
            Notify::Page
        });
        cx.request_redraw();
    }
}

impl<M: 'static> Default for PageControl<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> Container for PageControl<M> {}

impl<M: 'static> WidgetImpl<M> for PageControl<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Tabs,
            name: String::new(),
            value: self
                .strip
                .captions
                .get(self.strip.active)
                .map(|c| parse_mnemonic(c).0),
            checked: None,
            description: None,
        }
    }

    fn accessible_children(&self, cx: &AccessibilityCx<'_>) -> Vec<AccessibleChild> {
        self.strip
            .accessible_children(self.base.size().width, cx.font, cx.style, cx.metrics)
    }

    fn a11y_click(&mut self, id: u64, cx: &mut EventCx<'_, M>) -> bool {
        let index = id as usize;
        if index >= self.strip.captions.len() {
            return false;
        }
        self.change(index, false, cx);
        true
    }

    fn is_container(&self) -> bool {
        true
    }

    fn focusable(&self) -> bool {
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

    fn align_rect(&self, size: Size, _font: Option<&Font>, _style: TextStyle) -> Rect {
        TabStrip::page_area(size, &ThemeMetrics::default())
    }

    fn align_rect_themed(
        &self,
        size: Size,
        _font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Rect {
        TabStrip::page_area(size, metrics)
    }

    fn set_tab_captions(&mut self, captions: Vec<String>) -> Option<usize> {
        self.strip.captions = captions;
        let last = self.strip.captions.len().saturating_sub(1);
        self.strip.active = self.strip.active.min(last);
        self.strip.first = self.strip.first.min(self.strip.active);
        Some(self.strip.active)
    }

    fn take_notify(&mut self) -> Option<Notify> {
        std::mem::take(&mut self.pending).then_some(Notify::Page)
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        self.strip.paint(cx, rect, self.base.enabled);
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let hot = self.strip.hover(
            event.position,
            self.base.size().width,
            cx.font(),
            cx.style,
            &metrics,
            event.inside,
        );
        if event.kind == PointerKind::Down
            && let Some(index) = self.strip.pointer(
                event.position,
                self.base.size().width,
                cx.font(),
                cx.style,
                &metrics,
            )
        {
            self.change(index, false, cx);
        }
        if hot {
            cx.request_redraw();
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        match self.strip.key(event) {
            Some(index) => {
                self.change(index, false, cx);
                true
            }
            None => false,
        }
    }

    fn dialog_key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !self.ctrl_tab_pages {
            return false;
        }
        match self.strip.cycle(event) {
            Some(index) => {
                self.change(index, true, cx);
                true
            }
            None => false,
        }
    }

    fn dialog_char(&mut self, c: char, cx: &mut EventCx<'_, M>) -> bool {
        match self.strip.accelerator(c) {
            Some(index) => {
                self.change(index, false, cx);
                cx.notify = Some(Notify::PageAndControl);
                true
            }
            None => false,
        }
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.strip.focused = focused;
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for PageControl<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(n: usize) -> TabStrip {
        TabStrip {
            captions: (0..n).map(|i| format!("Tab {i}")).collect(),
            ..TabStrip::default()
        }
    }

    #[test]
    fn tabs_line_up_from_two_pixels_in() {
        let s = strip(3);
        let rects = s.rects(289, None, TextStyle::default(), &ThemeMetrics::default());
        assert_eq!(rects[0].1.x, 2);
        assert_eq!(rects[1].1.x, rects[0].1.right());
        assert_eq!(rects[0].1.height, 18);
        assert_eq!(
            TabStrip::selected_rect(rects[0].1, &ThemeMetrics::default()).y,
            0
        );
        assert_eq!(
            TabStrip::page_area(Size::new(289, 193), &ThemeMetrics::default()),
            Rect::new(4, 24, 281, 165)
        );
    }

    #[test]
    fn keys_and_wrapping() {
        let mut s = strip(3);
        let press = |key, modifiers| KeyEvent::press(key, modifiers);
        assert_eq!(s.key(&press(Key::Left, crate::Modifiers::NONE)), None);
        assert_eq!(s.key(&press(Key::Right, crate::Modifiers::NONE)), Some(1));
        let ctrl = crate::Modifiers {
            ctrl: true,
            ..crate::Modifiers::NONE
        };
        let ctrl_shift = crate::Modifiers {
            shift: true,
            ..ctrl
        };
        assert_eq!(s.cycle(&press(Key::Tab, ctrl_shift)), Some(2), "wraps");
        s.active = 2;
        assert_eq!(s.cycle(&press(Key::Tab, ctrl)), Some(0));
    }

    #[test]
    fn many_tabs_scroll() {
        let mut s = strip(30);
        assert!(s.overflows(200, None, TextStyle::default(), &ThemeMetrics::default()));
        assert!(s.select(
            20,
            200,
            None,
            TextStyle::default(),
            &ThemeMetrics::default()
        ));
        let rects = s.rects(200, None, TextStyle::default(), &ThemeMetrics::default());
        assert!(rects.iter().any(|(i, _)| *i == 20));
        assert!(s.first > 0);
    }
}
