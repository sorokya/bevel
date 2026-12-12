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
    widget::{
        Accessible, Align, Base, Container, EventCx, Notify, PointerEvent, PointerKind, Role,
        Wants, Widget, common_widget_methods, sealed::WidgetImpl,
    },
};

/// Unselected tabs start this far down; the selected one at the top.
const TAB_TOP: i32 = 2;
const TAB_HEIGHT: i32 = 18;
/// The page frame starts below the tabs.
const PAGE_TOP: i32 = TAB_TOP + TAB_HEIGHT;
const TAB_PAD: i32 = 6;
/// The scroll arrows shown when the tabs don't fit.
const ARROW: i32 = 16;

/// The row of tabs and the page frame.
#[derive(Debug, Default)]
pub(crate) struct TabStrip {
    pub captions: Vec<String>,
    pub active: usize,
    /// The first tab shown, when they don't all fit.
    first: usize,
    pub focused: bool,
}

impl TabStrip {
    fn width(caption: &str, font: Option<&Font>) -> i32 {
        let (text, _) = parse_mnemonic(caption);
        crate::text::measure(font, &text, TextStyle::default()).width + 2 * TAB_PAD
    }

    /// Whether the tabs need the scroll arrows in a control `width` wide.
    fn overflows(&self, width: i32, font: Option<&Font>) -> bool {
        let total: i32 = self.captions.iter().map(|c| Self::width(c, font)).sum();
        total > width - 2 * TAB_TOP
    }

    fn arrows(width: i32) -> Rect {
        Rect::new(width - 2 * ARROW, 0, 2 * ARROW, ARROW)
    }

    /// The unselected rectangle of each shown tab: `(index, rect)`.
    fn rects(&self, width: i32, font: Option<&Font>) -> Vec<(usize, Rect)> {
        let mut x = TAB_TOP;
        let limit = if self.overflows(width, font) {
            width - 2 * ARROW
        } else {
            width
        };
        let mut out = Vec::new();
        for (i, caption) in self.captions.iter().enumerate().skip(self.first) {
            let w = Self::width(caption, font);
            if x >= limit {
                break;
            }
            out.push((i, Rect::new(x, TAB_TOP, w, TAB_HEIGHT)));
            x += w;
        }
        out
    }

    /// The selected tab grows 2 px up and to each side.
    fn selected_rect(rect: Rect) -> Rect {
        Rect::new(
            rect.x - 2,
            rect.y - TAB_TOP,
            rect.width + 4,
            rect.height + TAB_TOP,
        )
    }

    fn tab_at(&self, point: Point, width: i32, font: Option<&Font>) -> Option<usize> {
        let rects = self.rects(width, font);
        // The selected tab is on top of its neighbors.
        if let Some((i, r)) = rects.iter().find(|(i, _)| *i == self.active)
            && Self::selected_rect(*r).contains(point)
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
    pub fn select(&mut self, index: usize, width: i32, font: Option<&Font>) -> bool {
        if index >= self.captions.len() || index == self.active {
            return false;
        }
        self.active = index;
        self.reveal(width, font);
        true
    }

    fn reveal(&mut self, width: i32, font: Option<&Font>) {
        if self.active < self.first {
            self.first = self.active;
        }
        while self.first < self.active
            && !self
                .rects(width, font)
                .iter()
                .any(|(i, r)| *i == self.active && r.right() <= width - 2 * ARROW)
        {
            self.first += 1;
        }
    }

    /// The area inside the page frame where pages go (VCL's `DisplayRect` plus 2 at the
    /// top).
    pub fn page_area(size: Size) -> Rect {
        Rect::new(4, PAGE_TOP + 4, size.width - 8, size.height - PAGE_TOP - 8)
    }

    /// A press on the tabs or the arrows: returns the tab to select.
    fn pointer(&mut self, point: Point, width: i32, font: Option<&Font>) -> Option<usize> {
        if self.overflows(width, font) && Self::arrows(width).contains(point) {
            if point.x < width - ARROW {
                self.first = self.first.saturating_sub(1);
            } else if self
                .rects(width, font)
                .last()
                .is_some_and(|(i, r)| *i + 1 < self.captions.len() || r.right() > width - 2 * ARROW)
            {
                self.first += 1;
            }
            return None;
        }
        self.tab_at(point, width, font)
    }

    /// The keys of a focused tab control: Left/Up and Right/Down, no wrapping.
    fn key(&self, event: &KeyEvent) -> Option<usize> {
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
    fn cycle(&self, event: &KeyEvent) -> Option<usize> {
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

    fn accelerator(&self, c: char) -> Option<usize> {
        let c = c.to_lowercase().next()?;
        self.captions
            .iter()
            .position(|caption| mnemonic_char(caption) == Some(c))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect, enabled: bool) {
        let s = cx.scheme;
        let font = cx.text.font;
        cx.list().fill_rect(rect, s.button_face);
        // The page frame: soft raised, like a push button.
        let page = Rect::new(
            rect.x,
            rect.y + PAGE_TOP,
            rect.width,
            rect.height - PAGE_TOP,
        );
        crate::frame::paint_button_edge(cx.list(), page, false, s);
        let overflow = self.overflows(rect.width, font);
        let clip = if overflow {
            Rect::new(rect.x, rect.y, rect.width - 2 * ARROW, rect.height)
        } else {
            rect
        };
        cx.list().push_clip(clip);
        let rects = self.rects(rect.width, font);
        let mut selected = None;
        for (i, r) in &rects {
            let r = r.translate(rect.origin());
            if *i == self.active {
                selected = Some((*i, Self::selected_rect(r)));
                continue;
            }
            self.paint_tab(cx, *i, r, false, enabled);
        }
        if let Some((i, r)) = selected {
            self.paint_tab(cx, i, r, true, enabled);
            // The first tab doesn't break the page's left edge.
            if r.x <= rect.x {
                let edge = Rect::new(rect.x, r.bottom(), 1, 2);
                cx.list().fill_rect(edge, s.button_highlight);
                cx.list()
                    .fill_rect(Rect::new(rect.x + 1, r.bottom() + 1, 1, 1), s.button_light);
            }
        }
        cx.list().pop_clip();
        if overflow {
            let arrows = Self::arrows(rect.width).translate(rect.origin());
            let (left, right) = (
                Rect::new(arrows.x, arrows.y, ARROW, ARROW),
                Rect::new(arrows.x + ARROW, arrows.y, ARROW, ARROW),
            );
            let more = rects.last().is_some_and(|(i, r)| {
                *i + 1 < self.captions.len() || r.right() > rect.width - 2 * ARROW
            });
            arrow_button(cx, left, &LEFT, false, self.first > 0);
            arrow_button(cx, right, &RIGHT, false, more);
        }
    }

    /// One tab with its rounded corners (measured pixel maps): highlight on the left and
    /// top, light inside them, shadow and dark shadow on the right.
    fn paint_tab(
        &self,
        cx: &mut PaintCx<'_>,
        index: usize,
        r: Rect,
        selected: bool,
        enabled: bool,
    ) {
        let s = cx.scheme;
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
        let (text, underline) = parse_mnemonic(&self.captions[index]);
        let width = cx.measure(&text, TextStyle::default()).width;
        // Centered, with the cap height 5 px below the tab's top (selected or not).
        let origin = Point::new(r.x + (r.width - width) / 2, r.y + 3);
        let color = s.button_text;
        cx.caption_text(origin, &text, color, enabled, underline);
        if selected && self.focused {
            cx.focus_rect(r.inset(3));
        }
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

    pub fn tab_index(&self) -> usize {
        self.strip.active
    }

    /// Selects a tab without sending a message.
    pub fn set_tab_index(&mut self, index: usize) {
        if index < self.strip.captions.len() {
            self.strip.active = index;
            self.strip.first = self.strip.first.min(index);
        }
    }

    pub fn set_tabs<S: Into<String>>(&mut self, tabs: impl IntoIterator<Item = S>) {
        self.strip.captions = tabs.into_iter().map(Into::into).collect();
        self.strip.active = self
            .strip
            .active
            .min(self.strip.captions.len().saturating_sub(1));
        self.strip.first = 0;
    }

    fn change(&mut self, index: usize, cx: &mut EventCx<'_, M>) {
        if self.strip.select(index, self.base.size().width, cx.font())
            && let Some(message) = &self.on_change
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
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            arrows: true,
            chars: false,
            all_keys: false,
        }
    }

    fn align_rect(&self, size: Size, _font: Option<&Font>) -> Rect {
        TabStrip::page_area(size)
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        self.strip.paint(cx, rect, self.base.enabled);
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if event.kind == PointerKind::Down
            && let Some(index) =
                self.strip
                    .pointer(event.position, self.base.size().width, cx.font())
        {
            self.change(index, cx);
        }
        cx.request_redraw();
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

    pub fn caption(&self) -> &str {
        &self.caption
    }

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
    pub fn new() -> Self {
        Self {
            base: Base::with_size(289, 193),
            strip: TabStrip::default(),
            on_change: None,
            pending: false,
        }
    }

    common_widget_methods!();

    /// Sends `message(page)` when the user selects a page.
    pub fn on_change(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// The index of the page shown (VCL's `ActivePageIndex`).
    pub fn active_page(&self) -> usize {
        self.strip.active
    }

    /// Shows page `index`, without sending a message.
    pub fn set_active_page(&mut self, index: usize) {
        self.strip.active = index;
        self.strip.first = self.strip.first.min(index);
        self.pending = true;
    }

    pub fn page_count(&self) -> usize {
        self.strip.captions.len()
    }

    /// Selects a page as the user did; `focus` moves the focus into it (Ctrl+Tab).
    fn change(&mut self, index: usize, focus: bool, cx: &mut EventCx<'_, M>) {
        if self.strip.select(index, self.base.size().width, cx.font())
            && let Some(message) = &self.on_change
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
        }
    }

    fn is_container(&self) -> bool {
        true
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            arrows: true,
            chars: false,
            all_keys: false,
        }
    }

    fn align_rect(&self, size: Size, _font: Option<&Font>) -> Rect {
        TabStrip::page_area(size)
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
        if event.kind == PointerKind::Down
            && let Some(index) =
                self.strip
                    .pointer(event.position, self.base.size().width, cx.font())
        {
            self.change(index, false, cx);
        }
        cx.request_redraw();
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
        let rects = s.rects(289, None);
        assert_eq!(rects[0].1.x, 2);
        assert_eq!(rects[1].1.x, rects[0].1.right());
        assert_eq!(rects[0].1.height, 18);
        assert_eq!(TabStrip::selected_rect(rects[0].1).y, 0);
        assert_eq!(
            TabStrip::page_area(Size::new(289, 193)),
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
        assert!(s.overflows(200, None));
        assert!(s.select(20, 200, None));
        let rects = s.rects(200, None);
        assert!(rects.iter().any(|(i, _)| *i == 20));
        assert!(s.first > 0);
    }
}
