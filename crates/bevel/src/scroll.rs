//! The scroll bar part every scrolling widget embeds (Win32's `WS_VSCROLL`/`WS_HSCROLL` bars
//! and `SBS_VERT`/`SBS_HORZ` controls). Geometry and colors are measured on Windows 98 and
//! 2000; timings and the thumb's snap-back zone come from Wine (docs/milestones/M2.md).

use std::time::Duration;

use crate::{
    geometry::{Point, Rect},
    input::{Key, KeyEvent},
    paint::PaintCx,
    theme::classic::Edge,
    widget::{EventCx, PointerEvent, PointerKind},
};

/// The thickness of a scroll bar and the length of its arrow buttons (`SM_CXVSCROLL`).
pub(crate) const SIZE: i32 = 16;
/// The shortest thumb (measured on Notepad 98 and 2000).
const MIN_THUMB: i32 = 8;
/// Below this much track, there is no thumb (Wine's `SCROLL_MIN_RECT`).
const MIN_RECT: i32 = 4;
/// How long a held arrow or track waits before repeating, then how often it repeats.
const REPEAT_DELAY: Duration = Duration::from_millis(200);
const REPEAT_INTERVAL: Duration = Duration::from_millis(50);
/// Lines one mouse-wheel notch scrolls by default (`SPI_GETWHEELSCROLLLINES`'s default).
pub(crate) const DEFAULT_WHEEL_LINES: i32 = 3;

/// Wayland compositors and X11/libinput report a wheel click without a `value120`/smooth
/// valuator increment as one axis step of 15 logical pixels. On Linux, bevel treats 15
/// logical pixels of a pixel delta as one notch, so it becomes `wheel_lines` lines just
/// like a LineDelta notch.
#[cfg(target_os = "linux")]
pub(crate) const WHEEL_NOTCH_PIXELS: f64 = 15.0;

/// The OS's lines-per-wheel-notch setting where the platform exposes it
/// (`SPI_GETWHEELSCROLLLINES` on Windows). `None` means the platform has no readable
/// setting and the caller should keep [`DEFAULT_WHEEL_LINES`].
#[cfg(windows)]
#[allow(unsafe_code)] // `SystemParametersInfoW` reads the user's wheel setting; no pointers escape.
pub(crate) fn os_wheel_lines() -> Option<i32> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETWHEELSCROLLLINES, SystemParametersInfoW,
    };

    let mut lines: u32 = 0;
    // SAFETY: `lines` is a live, properly aligned `u32` that `SystemParametersInfoW`
    // writes for `SPI_GETWHEELSCROLLLINES`, and the call is made on the UI thread.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWHEELSCROLLLINES,
            0,
            (&mut lines as *mut u32).cast(),
            0,
        )
    };
    // WHEEL_PAGESCROLL is `u32::MAX`; bevel has no page-scroll wheel mode, so fall back to
    // the default there, as winit does for the same setting.
    (ok != 0 && lines != 0 && lines != u32::MAX && lines <= i32::MAX as u32).then_some(lines as i32)
}

/// The OS's lines-per-wheel-notch setting, when the platform has one.
#[cfg(not(windows))]
pub(crate) fn os_wheel_lines() -> Option<i32> {
    None
}

/// Which way a scroll bar runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Orientation {
    /// Left to right.
    #[default]
    Horizontal,
    /// Top to bottom.
    Vertical,
}

/// The parts of a scroll bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// The up or left arrow.
    Less,
    /// The track before the thumb.
    PageLess,
    Thumb,
    PageMore,
    /// The down or right arrow.
    More,
}

/// Where the parts of a bar are, in the bar's coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Geometry {
    pub less: Rect,
    pub more: Rect,
    /// Between the arrows.
    pub track: Rect,
    pub thumb: Option<Rect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pressed {
    part: Part,
    /// The pointer, relative to the bar.
    point: Point,
    /// Dragging the thumb: where in the thumb it was grabbed, and the position it started at.
    grab: i32,
    start: i32,
}

/// A scroll bar's state: its range, page and position, plus the part held down.
///
/// The range is `total` units of which `page` are visible; the position goes from 0 to
/// `total - page` (Win32's `SCROLLINFO` with `nMin` 0 and `nMax` `total - 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scroll {
    pub orientation: Orientation,
    total: i32,
    page: i32,
    pos: i32,
    /// Units an arrow click moves.
    pub line: i32,
    /// Units a track click moves; the page when `None`.
    pub step: Option<i32>,
    pub enabled: bool,
    pressed: Option<Pressed>,
    /// The part under the pointer, for the XP hot look.
    hovered: Option<Part>,
}

impl Scroll {
    pub fn new(orientation: Orientation) -> Self {
        Self {
            orientation,
            total: 0,
            page: 0,
            pos: 0,
            line: 1,
            step: None,
            enabled: true,
            pressed: None,
            hovered: None,
        }
    }

    pub fn pos(&self) -> i32 {
        self.pos
    }

    pub fn page(&self) -> i32 {
        self.page
    }

    /// The largest position.
    pub fn max_pos(&self) -> i32 {
        (self.total - self.page).max(0)
    }

    /// Whether there is anything to scroll.
    pub fn scrollable(&self) -> bool {
        self.enabled && self.total > self.page
    }

    /// Sets the range, keeping the position inside it. Returns whether the position changed.
    pub fn set_range(&mut self, total: i32, page: i32) -> bool {
        self.total = total.max(0);
        self.page = page.max(0);
        self.set_pos(self.pos)
    }

    /// Moves to `pos`, clamped to the range. Returns whether the position changed.
    pub fn set_pos(&mut self, pos: i32) -> bool {
        let pos = pos.clamp(0, self.max_pos());
        let changed = pos != self.pos;
        self.pos = pos;
        changed
    }

    /// Whether a part is held down (the widget should keep sending pointer events here).
    pub fn is_pressed(&self) -> bool {
        self.pressed.is_some()
    }

    fn along(&self, p: Point) -> i32 {
        match self.orientation {
            Orientation::Horizontal => p.x,
            Orientation::Vertical => p.y,
        }
    }

    /// A rectangle `start..start + len` along the bar, full width across it.
    fn span(&self, bar: Rect, start: i32, len: i32) -> Rect {
        match self.orientation {
            Orientation::Horizontal => Rect::new(bar.x + start, bar.y, len, bar.height),
            Orientation::Vertical => Rect::new(bar.x, bar.y + start, bar.width, len),
        }
    }

    pub fn geometry(&self, bar: Rect) -> Geometry {
        let (len, thick) = match self.orientation {
            Orientation::Horizontal => (bar.width, bar.height),
            Orientation::Vertical => (bar.height, bar.width),
        };
        let mut arrow = thick;
        let mut room = true;
        if len <= 2 * arrow + MIN_RECT {
            // Too short for a thumb: the arrows share the length (Wine's
            // `SCROLL_GetScrollBarRect`).
            arrow = if len > MIN_RECT {
                (len - MIN_RECT) / 2
            } else {
                0
            };
            room = false;
        }
        let less = self.span(bar, 0, arrow);
        let more = self.span(bar, len - arrow, arrow);
        let track_len = (len - 2 * arrow).max(0);
        let track = self.span(bar, arrow, track_len);
        let thumb = (room && self.scrollable())
            .then(|| {
                let size =
                    (i64::from(track_len) * i64::from(self.page) / i64::from(self.total)) as i32;
                let size = size.max(MIN_THUMB);
                (size < track_len).then(|| {
                    let free = track_len - size;
                    let offset = (i64::from(free) * i64::from(self.pos)
                        / i64::from(self.max_pos().max(1))) as i32;
                    self.span(bar, arrow + offset, size)
                })
            })
            .flatten();
        Geometry {
            less,
            more,
            track,
            thumb,
        }
    }

    pub fn hit(&self, bar: Rect, point: Point) -> Option<Part> {
        if !bar.contains(point) {
            return None;
        }
        let g = self.geometry(bar);
        if g.less.contains(point) {
            return Some(Part::Less);
        }
        if g.more.contains(point) {
            return Some(Part::More);
        }
        let thumb = g.thumb?;
        if thumb.contains(point) {
            Some(Part::Thumb)
        } else if self.along(point) < self.along(thumb.origin()) {
            Some(Part::PageLess)
        } else {
            Some(Part::PageMore)
        }
    }

    /// The amount a track click moves.
    fn page_step(&self) -> i32 {
        self.step.unwrap_or(self.page).max(1)
    }

    /// Does what clicking `part` does. Returns whether the position changed.
    fn step(&mut self, part: Part) -> bool {
        let delta = match part {
            Part::Less => -self.line,
            Part::More => self.line,
            Part::PageLess => -self.page_step(),
            Part::PageMore => self.page_step(),
            Part::Thumb => 0,
        };
        self.set_pos(self.pos + delta)
    }

    /// The position for the thumb dragged to `point`, or the start position when the
    /// pointer is too far from the bar (Win32 snaps the thumb back).
    fn drag_pos(&self, bar: Rect, pressed: Pressed) -> i32 {
        let thick = match self.orientation {
            Orientation::Horizontal => bar.height,
            Orientation::Vertical => bar.width,
        };
        let (across, along) = (8 * thick, 2 * thick);
        let zone = match self.orientation {
            Orientation::Horizontal => Rect::new(
                bar.x - along,
                bar.y - across,
                bar.width + 2 * along,
                bar.height + 2 * across,
            ),
            Orientation::Vertical => Rect::new(
                bar.x - across,
                bar.y - along,
                bar.width + 2 * across,
                bar.height + 2 * along,
            ),
        };
        if !zone.contains(pressed.point) {
            return pressed.start;
        }
        let g = self.geometry(bar);
        let Some(thumb) = g.thumb else {
            return self.pos;
        };
        let size = self.along(Point::new(thumb.width, thumb.height));
        let free = self.along(Point::new(g.track.width, g.track.height)) - size;
        if free <= 0 {
            return 0;
        }
        let offset = self.along(pressed.point) - pressed.grab - self.along(g.track.origin());
        let offset = offset.clamp(0, free);
        // Round to the nearest position.
        ((i64::from(offset) * i64::from(self.max_pos()) + i64::from(free) / 2) / i64::from(free))
            as i32
    }

    /// A pointer event, relative to the widget, for a bar at `bar`. Returns whether the
    /// position changed. The widget must give every event to the bar while it
    /// [`is_pressed`](Self::is_pressed).
    pub fn pointer<M>(&mut self, bar: Rect, event: PointerEvent, cx: &mut EventCx<'_, M>) -> bool {
        match event.kind {
            PointerKind::Down => {
                if !self.scrollable() {
                    return false;
                }
                let Some(part) = self.hit(bar, event.position) else {
                    return false;
                };
                let thumb = self.geometry(bar).thumb.unwrap_or_default();
                self.pressed = Some(Pressed {
                    part,
                    point: event.position,
                    grab: self.along(event.position) - self.along(thumb.origin()),
                    start: self.pos,
                });
                cx.request_redraw();
                if part == Part::Thumb {
                    false
                } else {
                    cx.set_timer(REPEAT_DELAY);
                    self.step(part)
                }
            }
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave => {
                // The hot look follows the element under the pointer, painted only when it
                // changes (idle stays at 0% CPU).
                let hovered = if event.inside {
                    self.hit(bar, event.position)
                } else {
                    None
                };
                if hovered != self.hovered {
                    self.hovered = hovered;
                    cx.request_redraw();
                }
                let Some(mut pressed) = self.pressed else {
                    return false;
                };
                let was_over = self.hit(bar, pressed.point) == Some(pressed.part);
                pressed.point = event.position;
                self.pressed = Some(pressed);
                if pressed.part == Part::Thumb {
                    let pos = self.drag_pos(bar, pressed);
                    let changed = self.set_pos(pos);
                    if changed {
                        cx.request_redraw();
                    }
                    changed
                } else {
                    if was_over != (self.hit(bar, event.position) == Some(pressed.part)) {
                        cx.request_redraw();
                    }
                    false
                }
            }
            PointerKind::Up => {
                if self.pressed.take().is_some() {
                    cx.stop_timer();
                    cx.request_redraw();
                }
                false
            }
        }
    }

    /// The repeat timer fired. Returns whether the position changed.
    pub fn timer<M>(&mut self, bar: Rect, cx: &mut EventCx<'_, M>) -> bool {
        let Some(pressed) = self.pressed else {
            return false;
        };
        if pressed.part == Part::Thumb {
            return false;
        }
        cx.set_timer(REPEAT_INTERVAL);
        // A held track stops once the thumb reaches the pointer; a held arrow pauses while
        // the pointer is off it.
        if self.hit(bar, pressed.point) == Some(pressed.part) {
            let changed = self.step(pressed.part);
            if changed {
                cx.request_redraw();
            }
            changed
        } else {
            false
        }
    }

    /// The keys of a focused scroll bar control. Returns `Some(changed)` if it used the key.
    pub fn key(&mut self, event: &KeyEvent) -> Option<bool> {
        if !event.pressed {
            return None;
        }
        let pos = match event.key {
            Key::Up | Key::Left => self.pos - self.line,
            Key::Down | Key::Right => self.pos + self.line,
            Key::PageUp => self.pos - self.page_step(),
            Key::PageDown => self.pos + self.page_step(),
            Key::Home => 0,
            Key::End => self.max_pos(),
            _ => return None,
        };
        Some(self.set_pos(pos))
    }

    /// Paints the bar at `bar` (host coordinates).
    pub fn paint(&self, cx: &mut PaintCx<'_>, bar: Rect) {
        let s = cx.scheme;
        let g = self.geometry(bar);
        let active = self.scrollable();
        // The part held down, while the pointer is over it.
        let held = self.pressed.and_then(|p| {
            let local = bar.origin() - cx.rect.origin();
            let local_bar = Rect::new(local.x, local.y, bar.width, bar.height);
            (self.hit(local_bar, p.point) == Some(p.part) || p.part == Part::Thumb)
                .then_some(p.part)
        });
        let kind = match self.orientation {
            Orientation::Vertical => Kind::Vertical,
            Orientation::Horizontal => Kind::Horizontal,
        };
        let track_name = match kind {
            Kind::Vertical => "ScrollBar.Track.VertNormal",
            Kind::Horizontal => "ScrollBar.Track.HorizNormal",
        };
        let themed = cx.part_named(track_name).is_some();

        if themed {
            cx.nine_slice_named(track_name, g.track);
            // A held track part darkens in the theme's thumb-pressed family; there is no
            // measured XP track-pressed art, so the held region keeps the normal track.
        } else {
            // The track: a checkerboard of face and highlight, aligned to the screen. A held
            // track part is drawn darker (Win32 inverts it).
            cx.list().fill_rect(g.track, s.button_face);
            checker(cx, g.track, s.button_highlight);
            if let Some(thumb) = g.thumb
                && let Some(part @ (Part::PageLess | Part::PageMore)) = held
            {
                let rect = match (part, self.orientation) {
                    (Part::PageLess, Orientation::Vertical) => {
                        Rect::new(g.track.x, g.track.y, g.track.width, thumb.y - g.track.y)
                    }
                    (Part::PageLess, Orientation::Horizontal) => {
                        Rect::new(g.track.x, g.track.y, thumb.x - g.track.x, g.track.height)
                    }
                    (_, Orientation::Vertical) => Rect::new(
                        g.track.x,
                        thumb.bottom(),
                        g.track.width,
                        g.track.bottom() - thumb.bottom(),
                    ),
                    (_, Orientation::Horizontal) => Rect::new(
                        thumb.right(),
                        g.track.y,
                        g.track.right() - thumb.right(),
                        g.track.height,
                    ),
                };
                cx.list().fill_rect(rect, s.button_shadow);
                checker(cx, rect, s.button_dark_shadow);
            }
        }

        if let Some(thumb) = g.thumb {
            let name = match (kind, held == Some(Part::Thumb), self.hovered) {
                (Kind::Vertical, true, _) => "ScrollBar.ThumbVert.Pressed",
                (Kind::Horizontal, true, _) => "ScrollBar.ThumbHorz.Pressed",
                (Kind::Vertical, false, Some(Part::Thumb)) => "ScrollBar.ThumbVert.Hot",
                (Kind::Horizontal, false, Some(Part::Thumb)) => "ScrollBar.ThumbHorz.Hot",
                (Kind::Vertical, false, _) => "ScrollBar.ThumbVert.Normal",
                (Kind::Horizontal, false, _) => "ScrollBar.ThumbHorz.Normal",
            };
            if !cx.nine_slice_named(name, thumb) {
                cx.list().fill_rect(thumb, s.button_face);
                cx.edge(thumb, Edge::Raised);
            } else {
                let gripper = match kind {
                    Kind::Vertical => (
                        "ScrollBar.GripperVert.Normal",
                        cx.metrics().scrollbar_gripper_width,
                        cx.metrics().scrollbar_gripper_height,
                    ),
                    Kind::Horizontal => (
                        "ScrollBar.GripperHorz.Normal",
                        cx.metrics().scrollbar_gripper_height,
                        cx.metrics().scrollbar_gripper_width,
                    ),
                };
                let (name, w, h) = gripper;
                let rect = Rect::new(
                    thumb.x + (thumb.width - w) / 2,
                    thumb.y + (thumb.height - h) / 2,
                    w,
                    h,
                );
                cx.nine_slice_named(name, rect);
            }
        }

        for (rect, part) in [(g.less, Part::Less), (g.more, Part::More)] {
            let (name, glyph) = arrow_names(kind, part);
            let pressed = held == Some(part);
            let hot = self.hovered == Some(part);
            let name = if !active {
                disabled_name(name, kind, part)
            } else if pressed {
                pressed_name(name, kind, part)
            } else if hot {
                hot_name(name, kind, part)
            } else {
                name
            };
            if !cx.nine_slice_named(name, rect) {
                arrow_button(cx, rect, glyph, pressed, active);
            }
        }
    }
}

/// Which way a scroll bar runs, for choosing theme part names.
#[derive(Debug, Clone, Copy)]
enum Kind {
    Vertical,
    Horizontal,
}

/// The normal part name and Classic glyph of the less or more arrow.
fn arrow_names(kind: Kind, part: Part) -> (&'static str, &'static [&'static str]) {
    match (kind, part) {
        (Kind::Vertical, Part::Less) => ("ScrollBar.ArrowBtn.UpNormal", &UP),
        (Kind::Vertical, _) => ("ScrollBar.ArrowBtn.DownNormal", &DOWN),
        (Kind::Horizontal, Part::Less) => ("ScrollBar.ArrowBtn.LeftNormal", &LEFT),
        (Kind::Horizontal, _) => ("ScrollBar.ArrowBtn.RightNormal", &RIGHT),
    }
}

fn disabled_name(name: &'static str, _kind: Kind, _part: Part) -> &'static str {
    match name {
        "ScrollBar.ArrowBtn.UpNormal" => "ScrollBar.ArrowBtn.UpDisabled",
        "ScrollBar.ArrowBtn.DownNormal" => "ScrollBar.ArrowBtn.DownDisabled",
        "ScrollBar.ArrowBtn.LeftNormal" => "ScrollBar.ArrowBtn.LeftDisabled",
        _ => "ScrollBar.ArrowBtn.RightDisabled",
    }
}

fn hot_name(name: &'static str, _kind: Kind, _part: Part) -> &'static str {
    match name {
        "ScrollBar.ArrowBtn.UpNormal" => "ScrollBar.ArrowBtn.UpHot",
        "ScrollBar.ArrowBtn.DownNormal" => "ScrollBar.ArrowBtn.DownHot",
        "ScrollBar.ArrowBtn.LeftNormal" => "ScrollBar.ArrowBtn.LeftHot",
        _ => "ScrollBar.ArrowBtn.RightHot",
    }
}

fn pressed_name(name: &'static str, _kind: Kind, _part: Part) -> &'static str {
    match name {
        "ScrollBar.ArrowBtn.UpNormal" => "ScrollBar.ArrowBtn.UpPressed",
        "ScrollBar.ArrowBtn.DownNormal" => "ScrollBar.ArrowBtn.DownPressed",
        "ScrollBar.ArrowBtn.LeftNormal" => "ScrollBar.ArrowBtn.LeftPressed",
        _ => "ScrollBar.ArrowBtn.RightPressed",
    }
}

/// An arrow button: raised, or flat with the glyph moved down-right while held. The glyph
/// is embossed when the bar can't scroll.
pub(crate) fn arrow_button(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    glyph: &[&str],
    pushed: bool,
    active: bool,
) {
    if rect.is_empty() {
        return;
    }
    let s = cx.scheme;
    cx.list().fill_rect(rect, s.button_face);
    if pushed {
        crate::theme::classic::frame_rect(cx.list(), rect, s.button_shadow);
    } else {
        cx.edge(rect, Edge::Raised);
    }
    let h = glyph.len() as i32;
    let w = glyph.first().map_or(0, |r| r.len() as i32);
    // Measured in 16×16 buttons: up and down at (+4, +6), right at (+6, +4), all centered;
    // left at (+5, +4), a pixel left of center.
    let nudge = i32::from(glyph == LEFT.as_slice());
    let mut origin = Point::new(
        rect.x + (rect.width - w) / 2 - nudge,
        rect.y + (rect.height - h) / 2,
    );
    if pushed {
        origin = origin + Point::new(1, 1);
    }
    if active {
        cx.list().pattern(origin, glyph, s.button_text);
    } else {
        cx.list()
            .pattern(origin + Point::new(1, 1), glyph, s.button_highlight);
        cx.list().pattern(origin, glyph, s.button_shadow);
    }
}

/// Every other pixel of `rect` in `color`: the pixels where x + y is odd, in host
/// coordinates, so neighboring areas line up.
pub(crate) fn checker(cx: &mut PaintCx<'_>, rect: Rect, color: crate::color::Color) {
    let list = cx.list();
    for y in rect.y..rect.bottom() {
        let mut x = rect.x + i32::from((rect.x + y).rem_euclid(2) == 0);
        while x < rect.right() {
            list.fill_rect(Rect::new(x, y, 1, 1), color);
            x += 2;
        }
    }
}

pub(crate) const UP: [&str; 4] = ["...#...", "..###..", ".#####.", "#######"];
pub(crate) const DOWN: [&str; 4] = ["#######", ".#####.", "..###..", "...#..."];
pub(crate) const LEFT: [&str; 7] = ["...#", "..##", ".###", "####", ".###", "..##", "...#"];
pub(crate) const RIGHT: [&str; 7] = ["#...", "##..", "###.", "####", "###.", "##..", "#..."];

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(total: i32, page: i32) -> Scroll {
        let mut s = Scroll::new(Orientation::Vertical);
        s.set_range(total, page);
        s
    }

    const BAR: Rect = Rect::new(0, 0, 16, 200);

    #[test]
    fn the_thumb_is_proportional_to_the_page() {
        let g = bar(100, 50).geometry(BAR);
        assert_eq!(g.less, Rect::new(0, 0, 16, 16));
        assert_eq!(g.more, Rect::new(0, 184, 16, 16));
        assert_eq!(g.thumb, Some(Rect::new(0, 16, 16, 84)));
    }

    #[test]
    fn the_thumb_is_at_least_8_pixels() {
        let g = bar(100_000, 10).geometry(BAR);
        assert_eq!(g.thumb.map(|t| t.height), Some(MIN_THUMB));
    }

    #[test]
    fn the_thumb_reaches_the_end_at_the_last_position() {
        let mut s = bar(100, 50);
        s.set_pos(50);
        assert_eq!(s.geometry(BAR).thumb.map(|t| t.bottom()), Some(184));
        assert!(!s.set_pos(70), "clamped to total - page");
    }

    #[test]
    fn nothing_to_scroll_means_no_thumb() {
        assert_eq!(bar(10, 20).geometry(BAR).thumb, None);
        assert!(!bar(10, 20).scrollable());
    }

    #[test]
    fn a_short_bar_has_smaller_arrows_and_no_thumb() {
        let s = bar(100, 10);
        let g = s.geometry(Rect::new(0, 0, 16, 30));
        assert_eq!(g.less.height, 13);
        assert_eq!(g.thumb, None);
    }

    #[test]
    fn hits_find_each_part() {
        let s = bar(100, 50);
        assert_eq!(s.hit(BAR, Point::new(8, 5)), Some(Part::Less));
        assert_eq!(s.hit(BAR, Point::new(8, 50)), Some(Part::Thumb));
        assert_eq!(s.hit(BAR, Point::new(8, 150)), Some(Part::PageMore));
        assert_eq!(s.hit(BAR, Point::new(8, 195)), Some(Part::More));
        assert_eq!(s.hit(BAR, Point::new(20, 50)), None);
    }

    #[test]
    fn dragging_far_away_snaps_the_thumb_back() {
        let mut s = bar(100, 50);
        let pressed = Pressed {
            part: Part::Thumb,
            point: Point::new(8, 100),
            grab: 40,
            start: 0,
        };
        // The thumb's top 44 px into the 84 px it can move, near the bar: 44 / 84 of 50.
        assert_eq!(s.drag_pos(BAR, pressed), 26);
        // The same, 200 px to the side: back to the start.
        let away = Pressed {
            point: Point::new(208, 100),
            ..pressed
        };
        assert_eq!(s.drag_pos(BAR, away), 0);
        s.set_pos(10);
    }

    #[test]
    fn keys_move_by_line_page_and_to_the_ends() {
        let mut s = bar(100, 20);
        let press = |key| KeyEvent::press(key, crate::input::Modifiers::NONE);
        assert_eq!(s.key(&press(Key::Down)), Some(true));
        assert_eq!(s.pos(), 1);
        s.key(&press(Key::PageDown));
        assert_eq!(s.pos(), 21);
        s.key(&press(Key::End));
        assert_eq!(s.pos(), 80);
        s.key(&press(Key::Home));
        assert_eq!(s.pos(), 0);
        assert_eq!(s.key(&press(Key::Char('a'))), None);
    }
}
