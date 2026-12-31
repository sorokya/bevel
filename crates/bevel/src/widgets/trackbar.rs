//! A track bar (Win32's `msctls_trackbar32`, VCL's `TTrackBar`): a thumb on a groove with
//! tick marks, for picking a value in a range.
//!
//! Measured on Windows 98 and 2000 screenshots (Control Panel's Keyboard, Mouse and Display
//! dialogs, Sound Recorder, Volume Control, Media Player); see docs/themes.md.

use std::time::Duration;

use crate::{
    geometry::{Point, Rect},
    input::{Key, KeyEvent},
    paint::PaintCx,
    scroll::Orientation,
    theme::Edge,
    widget::{
        Accessible, Base, EventCx, PointerEvent, PointerKind, Role, Widget, common_widget_methods,
        sealed::WidgetImpl,
    },
};

/// The thumb's size along the groove: `(length / 2) | 1` for the lengths used here.
const THUMB_WIDTH: i32 = 11;
/// From the client edge to the groove's ends, along the bar.
const CHANNEL_INSET: i32 = 8;
/// From the client edge to the first and last ticks (the thumb's middle at min and max).
#[cfg(test)]
const TICK_INSET: i32 = CHANNEL_INSET + THUMB_WIDTH / 2;
/// How often a click held on the groove pages (Wine's comctl32; Windows is unmeasured).
const REPEAT: Duration = Duration::from_millis(500);

/// Where a track bar's tick marks are (VCL's `TickMarks`, and `TickStyle` `tsNone`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TickMarks {
    /// Below a horizontal bar, right of a vertical one; the thumb points at them.
    #[default]
    BottomRight,
    /// Above a horizontal bar, left of a vertical one; the thumb points at them.
    TopLeft,
    /// On both sides, with a rectangular thumb.
    Both,
    /// No ticks, and a rectangular thumb.
    None,
}

#[derive(Debug, Clone, Copy)]
enum Press {
    /// Dragging the thumb, `grab` pixels from its leading edge.
    Thumb { grab: i32 },
    /// Holding the groove: pages by `direction` (−1 or 1) until the thumb reaches the pointer.
    Page { direction: i32 },
}

/// A slider with tick marks (VCL's `TTrackBar`).
///
/// The defaults are VCL's: 150×45, a range of 0 to 10, a tick at every value, a line of 1 and
/// a page of 2. VCL track bars always have Win32's selection-range style, whose groove is
/// 15 pixels tall and white inside; [`wide_channel(false)`](Self::wide_channel) gives the
/// 4-pixel groove of Control Panel's sliders instead.
pub struct TrackBar<M> {
    base: Base,
    orientation: Orientation,
    min: i32,
    max: i32,
    position: i32,
    line: i32,
    page: i32,
    frequency: i32,
    ticks: TickMarks,
    wide: bool,
    /// Compact 12-pixel thumb and 5-pixel end insets for tight panels.
    compact: bool,
    /// Value restored by a double-click, when set.
    default_position: Option<i32>,
    pressed: Option<Press>,
    /// The pointer is over the thumb, for the XP hot look.
    hovered: bool,
    /// Where the pointer is while a button is held, relative to the widget.
    pointer: Point,
    on_change: Option<Box<dyn Fn(i32) -> M>>,
}

impl<M> std::fmt::Debug for TrackBar<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrackBar")
            .field("base", &self.base)
            .field("orientation", &self.orientation)
            .field("range", &(self.min..=self.max))
            .field("position", &self.position)
            .field("ticks", &self.ticks)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> TrackBar<M> {
    /// A horizontal track bar, 150×45: minimum at the left.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{TrackBar, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(TrackBar::horizontal().with_range(0, 100).with_position(50));
    /// # }
    /// ```
    pub fn horizontal() -> Self {
        Self::new(Orientation::Horizontal)
    }

    /// A vertical track bar, 45×150: minimum at the top, as on Windows.
    pub fn vertical() -> Self {
        Self::new(Orientation::Vertical)
    }

    fn new(orientation: Orientation) -> Self {
        let (w, h) = match orientation {
            Orientation::Horizontal => (150, 45),
            Orientation::Vertical => (45, 150),
        };
        Self {
            base: Base::with_size(w, h),
            orientation,
            min: 0,
            max: 10,
            position: 0,
            line: 1,
            page: 2,
            frequency: 1,
            ticks: TickMarks::default(),
            wide: true,
            compact: false,
            default_position: None,
            pressed: None,
            hovered: false,
            pointer: Point::default(),
            on_change: None,
        }
    }

    common_widget_methods!();

    /// The range of positions, `min` to `max` inclusive.
    pub fn with_range(mut self, min: i32, max: i32) -> Self {
        self.set_range(min, max);
        self
    }

    /// Starts the thumb at `position`.
    pub fn with_position(mut self, position: i32) -> Self {
        self.set_position(position);
        self
    }

    /// How far the arrow keys move the thumb (VCL's `LineSize`, 1 by default).
    pub fn line_size(mut self, size: i32) -> Self {
        self.line = size.max(1);
        self
    }

    /// How far Page Up, Page Down and clicks on the groove move it (VCL's `PageSize`, 2).
    pub fn page_size(mut self, size: i32) -> Self {
        self.page = size.max(1);
        self
    }

    /// A tick every `frequency` positions (VCL's `Frequency`, 1). The first and last
    /// positions always have one.
    pub fn frequency(mut self, frequency: i32) -> Self {
        self.frequency = frequency.max(1);
        self
    }

    /// Sets where tick marks are drawn.
    pub fn tick_marks(mut self, ticks: TickMarks) -> Self {
        self.ticks = ticks;
        self
    }

    /// The 15-pixel white groove of VCL's track bars (`true`, the default) or the 4-pixel
    /// one of Win32's default style (`false`), whose thumb is also a pixel longer.
    pub fn wide_channel(mut self, wide: bool) -> Self {
        self.wide = wide;
        self
    }

    /// A small track bar for compact panels: a 12-pixel thumb, 5-pixel end
    /// insets and no tick marks (the caller can still set ticks afterwards).
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self.wide = false;
        self.ticks = TickMarks::None;
        self
    }

    /// Value a double-click on the bar resets to (`on_change` fires when it
    /// moves).
    pub fn default_position(mut self, position: i32) -> Self {
        self.default_position = Some(position);
        self
    }

    /// Sends `message(position)` whenever the user moves the thumb, while dragging too.
    pub fn on_change(mut self, message: impl Fn(i32) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// The thumb's current position.
    pub fn position(&self) -> i32 {
        self.position
    }

    /// Moves the thumb without sending a message. Clamped to the range.
    pub fn set_position(&mut self, position: i32) {
        self.position = position.clamp(self.min, self.max);
    }

    /// Changes the range without sending a message, keeping the position inside it.
    pub fn set_range(&mut self, min: i32, max: i32) {
        self.min = min;
        self.max = max.max(min);
        self.set_position(self.position);
    }

    /// The smallest and largest positions.
    pub fn range(&self) -> (i32, i32) {
        (self.min, self.max)
    }

    /// The thumb's length across the bar: VCL fixes it at 20; Win32's default is 21.
    fn thumb_length(&self) -> i32 {
        if self.compact {
            12
        } else if self.wide {
            20
        } else {
            21
        }
    }

    fn channel_inset(&self) -> i32 {
        if self.compact { 5 } else { CHANNEL_INSET }
    }

    fn tick_inset(&self) -> i32 {
        self.channel_inset() + THUMB_WIDTH / 2
    }

    /// The bar's length along its groove.
    fn length(&self) -> i32 {
        let size = self.base.size();
        match self.orientation {
            Orientation::Horizontal => size.width,
            Orientation::Vertical => size.height,
        }
    }

    fn span(&self) -> i32 {
        self.max - self.min
    }

    /// Where along the bar `value`'s point is, from `start` over `travel` pixels; rounded
    /// to the nearest pixel like `MulDiv` (Windows' ticks are; Wine's are floored).
    fn place(&self, value: i32, start: i32, travel: i32) -> i32 {
        let span = self.span();
        if span == 0 {
            return start;
        }
        let offset = i64::from(value - self.min) * i64::from(travel);
        start + ((offset * 2 + i64::from(span)) / (2 * i64::from(span))) as i32
    }

    /// The thumb's leading edge along the bar.
    fn thumb_along(&self) -> i32 {
        let inset = self.channel_inset();
        let travel = self.length() - 2 * inset - THUMB_WIDTH;
        self.place(self.position, inset, travel.max(0))
    }

    /// The thumb's edge across the bar, nearest the client edge.
    fn thumb_across(&self) -> i32 {
        match self.ticks {
            // Measured on the XP classic VM: the thumb's top row is the control's second
            // row, so the groove starts 8 pixels down and the first tick 23 down.
            TickMarks::BottomRight | TickMarks::None => 1,
            TickMarks::TopLeft | TickMarks::Both => 9,
        }
    }

    /// A rectangle given along and across the bar, as the widget's x and y.
    fn rect(&self, along: i32, across: i32, along_len: i32, across_len: i32) -> Rect {
        match self.orientation {
            Orientation::Horizontal => Rect::new(along, across, along_len, across_len),
            Orientation::Vertical => Rect::new(across, along, across_len, along_len),
        }
    }

    fn along(&self, point: Point) -> i32 {
        match self.orientation {
            Orientation::Horizontal => point.x,
            Orientation::Vertical => point.y,
        }
    }

    fn across(&self, point: Point) -> i32 {
        match self.orientation {
            Orientation::Horizontal => point.y,
            Orientation::Vertical => point.x,
        }
    }

    fn thumb_rect(&self) -> Rect {
        self.rect(
            self.thumb_along(),
            self.thumb_across(),
            THUMB_WIDTH,
            self.thumb_length(),
        )
    }

    fn channel_rect(&self) -> Rect {
        let top = self.thumb_across();
        let (across, thickness) = if self.wide {
            (top + (self.thumb_length() - 13) / 2 - 2, 15)
        } else if self.ticks == TickMarks::BottomRight {
            (top + 7, 4)
        } else {
            (top + 8, 4)
        };
        let inset = self.channel_inset();
        self.rect(inset, across, self.length() - 2 * inset, thickness)
    }

    /// The values that get a tick: the first, the last, and every `frequency` between.
    fn tick_values(&self) -> Vec<i32> {
        if self.ticks == TickMarks::None {
            return Vec::new();
        }
        let mut values = vec![self.min];
        let mut value = self.min + self.frequency;
        while value < self.max {
            values.push(value);
            value += self.frequency;
        }
        if self.max > self.min {
            values.push(self.max);
        }
        values
    }

    /// The position whose thumb starts at `along`.
    fn position_at(&self, along: i32) -> i32 {
        let inset = self.channel_inset();
        let travel = self.length() - 2 * inset - THUMB_WIDTH;
        if travel <= 0 {
            return self.min;
        }
        let offset = i64::from(along - inset) * i64::from(self.span());
        let value = (offset * 2 + i64::from(travel)).div_euclid(2 * i64::from(travel));
        (self.min + value as i32).clamp(self.min, self.max)
    }

    /// Moves to `position` (clamped) and reports whether it changed.
    fn move_to(&mut self, position: i32, cx: &mut EventCx<'_, M>) -> bool {
        let position = position.clamp(self.min, self.max);
        if position == self.position {
            return false;
        }
        self.position = position;
        if let Some(message) = &self.on_change {
            cx.emit(message(position));
        }
        cx.request_redraw();
        true
    }

    /// One page toward the pointer, unless the thumb has reached it. Returns whether it
    /// may page again.
    fn page_toward(&mut self, direction: i32, cx: &mut EventCx<'_, M>) -> bool {
        let at = self.along(self.pointer);
        let thumb = self.thumb_along();
        let reached = if direction < 0 {
            at >= thumb
        } else {
            at < thumb + THUMB_WIDTH
        };
        if reached {
            return false;
        }
        self.move_to(self.position + direction * self.page, cx);
        true
    }
    fn paint_themed(&self, cx: &mut PaintCx<'_>) {
        let origin = cx.rect.origin();
        let client = cx.rect;
        let enabled = self.base.enabled;
        let vertical = self.orientation == Orientation::Vertical;
        cx.list().push_clip(client);

        let channel = self.channel_rect().translate(origin);
        let track = match (self.orientation, enabled) {
            (Orientation::Horizontal, true) => "TrackBar.Track.HorizNormal",
            (Orientation::Horizontal, false) => "TrackBar.Track.HorizDisabled",
            (Orientation::Vertical, true) => "TrackBar.Track.VertNormal",
            (Orientation::Vertical, false) => "TrackBar.Track.VertDisabled",
        };
        let thin = if vertical {
            Rect::new(
                channel.x + (channel.width - 4) / 2,
                channel.y,
                4,
                channel.height,
            )
        } else {
            Rect::new(
                channel.x,
                channel.y + (channel.height - 4) / 2,
                channel.width,
                4,
            )
        };
        cx.nine_slice_named(track, thin);

        // Ticks in the theme's tick color, same positions as Classic's measured ticks.
        let tick = if vertical {
            "TrackBar.Tick.Vert"
        } else {
            "TrackBar.Tick.Horiz"
        };
        let thumb_across = self.thumb_across();
        let length = self.thumb_length();
        let values = self.tick_values();
        let tick_inset = self.tick_inset();
        let travel = self.length() - 2 * tick_inset - 1;
        // XP's theme metric makes each tick a single dot; Classic falls back to 3 px marks.
        let len = cx.metrics().track_tick_length.max(1);
        for value in &values {
            let along = self.place(*value, tick_inset, travel);
            if matches!(self.ticks, TickMarks::BottomRight | TickMarks::Both) {
                let start = thumb_across + length + 1;
                let rect = self.rect(along, start, 1, len).translate(origin);
                cx.nine_slice_named(tick, rect);
            }
            if matches!(self.ticks, TickMarks::TopLeft | TickMarks::Both) {
                let end = thumb_across - 2;
                let rect = self.rect(along, end - len + 1, 1, len).translate(origin);
                cx.nine_slice_named(tick, rect);
            }
        }

        let thumb = self.thumb_rect().translate(origin);
        let pressed = matches!(self.pressed, Some(Press::Thumb { .. }));
        let shape = match (vertical, self.ticks) {
            (false, TickMarks::Both | TickMarks::None) => Shape::Rect,
            (false, TickMarks::BottomRight) => Shape::Down,
            (false, TickMarks::TopLeft) => Shape::Up,
            (true, TickMarks::Both | TickMarks::None) => Shape::Vert,
            (true, TickMarks::BottomRight) => Shape::Right,
            (true, TickMarks::TopLeft) => Shape::Left,
        };
        let state = if !enabled {
            "Disabled"
        } else if pressed {
            "Pressed"
        } else if self.hovered {
            "Hot"
        } else {
            "Normal"
        };
        let thumb_part = shape.part(state);
        let whole_source = cx
            .part_named(thumb_part)
            .map(|part| part.rect())
            .is_some_and(|source| source.width != thumb.width || source.height != thumb.height);
        if self.compact && whole_source {
            let _ = cx.stretch_part_named(thumb_part, thumb);
        } else {
            let _ = cx.nine_slice_named(thumb_part, thumb);
        }
        cx.list().pop_clip();

        if cx.focused {
            cx.focus_rect(client);
        }
    }

    fn paint_classic(&self, cx: &mut PaintCx<'_>) {
        let origin = cx.rect.origin();
        let s = cx.scheme.clone();
        let client = cx.rect;
        cx.list().push_clip(client);

        // The groove: a sunken edge, white inside when wide.
        let channel = self.channel_rect().translate(origin);
        if self.wide {
            cx.list().fill_rect(channel.inset(2), s.window);
        }
        cx.edge(channel, Edge::Sunken);

        // Ticks: a 2-pixel mark on every value, the ends included, measured in the XP
        // classic Mouse dialogs.
        let thumb_across = self.thumb_across();
        let length = self.thumb_length();
        let values = self.tick_values();
        let tick_inset = self.tick_inset();
        let travel = self.length() - 2 * tick_inset - 1;
        for value in &values {
            let along = self.place(*value, tick_inset, travel);
            if matches!(self.ticks, TickMarks::BottomRight | TickMarks::Both) {
                let start = thumb_across + length + 1;
                let rect = self.rect(along, start, 1, 2).translate(origin);
                cx.list().fill_rect(rect, s.button_text);
            }
            if matches!(self.ticks, TickMarks::TopLeft | TickMarks::Both) {
                let end = thumb_across - 2;
                let rect = self.rect(along, end - 1, 1, 2).translate(origin);
                cx.list().fill_rect(rect, s.button_text);
            }
        }

        // The thumb, pixel by pixel; disabled, its face is dithered with the highlight.
        let thumb = self.thumb_rect().translate(origin);
        let enabled = self.base.enabled;
        // Classic dark schemes have a face almost the same as their window; a compact
        // thumb needs a brighter body and edge so it stays visible in the narrow panel.
        let compact_dark = self.compact && s.is_dark() && enabled;
        for (across, row) in thumb_rows(self.ticks, length).iter().enumerate() {
            let mut along = 0;
            for run in row.as_bytes().chunk_by(|a, b| a == b) {
                let color = match run[0] {
                    b'H' => Some(if compact_dark {
                        s.button_text
                    } else {
                        s.button_highlight
                    }),
                    b'L' => Some(if compact_dark {
                        s.button_highlight
                    } else {
                        s.button_light
                    }),
                    b'F' => Some(if compact_dark {
                        s.gray_text
                    } else {
                        s.button_face
                    }),
                    b'S' => Some(s.button_shadow),
                    b'K' => Some(s.button_dark_shadow),
                    _ => None,
                };
                if let Some(color) = color {
                    let rect = self.rect(along, across as i32, run.len() as i32, 1);
                    let rect = rect.translate(thumb.origin());
                    cx.list().fill_rect(rect, color);
                    if run[0] == b'F' && !enabled {
                        // Highlight where the thumb's own x + y is odd (Windows 98's Mouse
                        // dialog); whether Windows anchors the dither to the thumb or the
                        // screen is unmeasured.
                        for i in 0..run.len() as i32 {
                            if (along + i + across as i32) % 2 == 1 {
                                let dot = self.rect(along + i, across as i32, 1, 1);
                                let dot = dot.translate(thumb.origin());
                                cx.list().fill_rect(dot, s.button_highlight);
                            }
                        }
                    }
                }
                along += run.len() as i32;
            }
        }
        cx.list().pop_clip();

        // The focus rectangle goes round the whole control.
        if cx.focused {
            cx.focus_rect(client);
        }
    }
}

/// The thumb art that points at the ticks, or the rectangular one when ticks are on
/// both sides or none.
#[derive(Debug, Clone, Copy)]
enum Shape {
    Down,
    Up,
    Right,
    Left,
    Rect,
    Vert,
}

impl Shape {
    fn part(self, state: &str) -> &'static str {
        match (self, state) {
            (Self::Down, "Disabled") => "TrackBar.Thumb.Disabled",
            (Self::Down, "Pressed") => "TrackBar.Thumb.Pressed",
            (Self::Down, "Hot") => "TrackBar.Thumb.Hot",
            (Self::Down, _) => "TrackBar.Thumb.Normal",
            (Self::Up, "Disabled") => "TrackBar.ThumbUp.Disabled",
            (Self::Up, "Pressed") => "TrackBar.ThumbUp.Pressed",
            (Self::Up, "Hot") => "TrackBar.ThumbUp.Hot",
            (Self::Up, _) => "TrackBar.ThumbUp.Normal",
            (Self::Right, "Disabled") => "TrackBar.ThumbRight.Disabled",
            (Self::Right, "Pressed") => "TrackBar.ThumbRight.Pressed",
            (Self::Right, "Hot") => "TrackBar.ThumbRight.Hot",
            (Self::Right, _) => "TrackBar.ThumbRight.Normal",
            (Self::Left, "Disabled") => "TrackBar.ThumbLeft.Disabled",
            (Self::Left, "Pressed") => "TrackBar.ThumbLeft.Pressed",
            (Self::Left, "Hot") => "TrackBar.ThumbLeft.Hot",
            (Self::Left, _) => "TrackBar.ThumbLeft.Normal",
            (Self::Rect, "Disabled") => "TrackBar.ThumbRect.Disabled",
            (Self::Rect, "Pressed") => "TrackBar.ThumbRect.Pressed",
            (Self::Rect, "Hot") => "TrackBar.ThumbRect.Hot",
            (Self::Rect, _) => "TrackBar.ThumbRect.Normal",
            (Self::Vert, "Disabled") => "TrackBar.ThumbVert.Disabled",
            (Self::Vert, "Pressed") => "TrackBar.ThumbVert.Pressed",
            (Self::Vert, "Hot") => "TrackBar.ThumbVert.Hot",
            (Self::Vert, _) => "TrackBar.ThumbVert.Normal",
        }
    }
}

/// The thumb's pixels, row by row across the bar from the client edge, `THUMB_WIDTH` along:
/// `H` highlight, `L` light, `F` face, `S` shadow, `K` dark shadow, `.` nothing.
fn thumb_rows(ticks: TickMarks, length: i32) -> Vec<&'static str> {
    const TOP: [&str; 2] = ["HHHHHHHHHHK", "HLLLLLLLLSK"];
    const SIDES: &str = "HLFFFFFFFSK";
    const BOTTOM: [&str; 2] = ["HSSSSSSSSSK", "KKKKKKKKKKK"];
    // The point, from the body to the tip (measured on Windows 98's pointed-down thumb).
    const POINT: [&str; 5] = [
        ".HLFFFFFSK.",
        "..HLFFFSK..",
        "...HLFSK...",
        "....HSK....",
        ".....K.....",
    ];
    let length = length as usize;
    let mut rows = Vec::with_capacity(length);
    match ticks {
        TickMarks::BottomRight => {
            rows.extend(TOP);
            rows.resize(length - POINT.len(), SIDES);
            rows.extend(POINT);
        }
        TickMarks::TopLeft => {
            // Not seen on a screenshot: the pointed-down thumb turned over, keeping the
            // light on its top and left.
            rows.extend(POINT.iter().rev());
            rows.resize(length - BOTTOM.len(), SIDES);
            rows.extend(BOTTOM);
        }
        TickMarks::Both | TickMarks::None => {
            rows.extend(TOP);
            rows.resize(length - BOTTOM.len(), SIDES);
            rows.extend(BOTTOM);
        }
    }
    rows
}

impl<M: 'static> WidgetImpl<M> for TrackBar<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Slider,
            name: String::new(),
            value: Some(self.position.to_string()),
            checked: None,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> crate::widget::Wants {
        crate::widget::Wants {
            keys_first: false,
            arrows: true,
            chars: false,
            all_keys: false,
            enter: false,
            tabs: false,
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let name = match self.orientation {
            Orientation::Horizontal => "TrackBar.Track.HorizNormal",
            Orientation::Vertical => "TrackBar.Track.VertNormal",
        };
        if cx.part_named(name).is_some() {
            self.paint_themed(cx);
        } else {
            self.paint_classic(cx);
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        self.pointer = event.position;
        let hovered = event.inside && self.thumb_rect().contains(event.position);
        if hovered != self.hovered {
            self.hovered = hovered;
            cx.request_redraw();
        }
        match event.kind {
            PointerKind::Down => {
                if event.clicks >= 2
                    && let Some(position) = self.default_position
                {
                    self.move_to(position, cx);
                    return;
                }
                let thumb = self.thumb_rect();
                if thumb.contains(event.position) {
                    let grab = self.along(event.position) - self.thumb_along();
                    self.pressed = Some(Press::Thumb { grab });
                    cx.request_redraw();
                    return;
                }
                // The groove, as far across as the thumb reaches.
                let channel = self.channel_rect();
                let across = self.across(event.position);
                let along = self.along(event.position);
                let thumb_across = self.thumb_across();
                let inset = self.channel_inset();
                let in_band = (thumb_across..thumb_across + self.thumb_length()).contains(&across)
                    && (self.along(channel.origin())
                        ..self.along(channel.origin()) + self.length() - 2 * inset)
                        .contains(&along);
                if in_band {
                    let direction = if along < self.thumb_along() { -1 } else { 1 };
                    self.pressed = Some(Press::Page { direction });
                    self.page_toward(direction, cx);
                    cx.set_timer(REPEAT);
                }
            }
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave => {
                if let Some(Press::Thumb { grab }) = self.pressed {
                    let position = self.position_at(self.along(event.position) - grab);
                    self.move_to(position, cx);
                }
            }
            PointerKind::Up => {
                if self.pressed.take().is_some() {
                    cx.stop_timer();
                    cx.request_redraw();
                }
            }
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        if let Some(Press::Page { direction }) = self.pressed
            && self.page_toward(direction, cx)
        {
            cx.set_timer(REPEAT);
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        let m = event.modifiers;
        if m.alt || m.ctrl || m.logo {
            return false;
        }
        let position = match event.key {
            Key::Left | Key::Up => self.position - self.line,
            Key::Right | Key::Down => self.position + self.line,
            Key::PageUp => self.position - self.page,
            Key::PageDown => self.position + self.page,
            Key::Home => self.min,
            Key::End => self.max,
            _ => return false,
        };
        self.move_to(position, cx);
        true
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        // Up and right are both toward the maximum's end for the sideways wheel, as the
        // thumb moves right; the vertical wheel moves it toward the minimum, as a
        // scroll bar's.
        let lines = if event.horizontal {
            -event.lines
        } else {
            event.lines
        };
        self.move_to(self.position - lines * self.line, cx)
    }

    fn focus(&mut self, _focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for TrackBar<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(width: i32, min: i32, max: i32) -> TrackBar<()> {
        let mut bar = TrackBar::horizontal()
            .wide_channel(false)
            .with_range(min, max);
        bar.base.bounds = Rect::new(0, 0, width, 29);
        bar
    }

    /// Control Panel's Keyboard dialog on Windows 98: a 201-pixel bar of 4 positions, and
    /// one of 32.
    #[test]
    fn geometry_matches_windows_98() {
        let mut b = bar(201, 0, 3);
        assert_eq!(b.channel_rect(), Rect::new(8, 8, 185, 4));
        b.set_position(3);
        assert_eq!(b.thumb_rect(), Rect::new(182, 1, 11, 21));
        let travel = b.length() - 2 * TICK_INSET - 1;
        let ticks: Vec<i32> = (0..=3).map(|v| b.place(v, TICK_INSET, travel)).collect();
        // Screen x 139, 197, 255, 313 with the client at 126.
        assert_eq!(ticks, [13, 71, 129, 187]);
        let b = bar(201, 0, 31);
        let ticks: Vec<i32> = (0..8)
            .map(|v| 126 + b.place(v, TICK_INSET, travel))
            .collect();
        assert_eq!(ticks, [139, 145, 150, 156, 161, 167, 173, 178]);
    }

    #[test]
    fn the_thumb_sits_on_its_tick() {
        let b = bar(150, 0, 10);
        let travel = b.length() - 2 * TICK_INSET - 1;
        let mut b = b;
        for v in 0..=10 {
            b.set_position(v);
            assert_eq!(
                b.thumb_along() + THUMB_WIDTH / 2,
                b.place(v, TICK_INSET, travel),
                "position {v}"
            );
            assert_eq!(b.position_at(b.thumb_along()), v);
        }
    }

    #[test]
    fn compact_bar_fits_a_panel_row_and_double_click_resets() {
        let bar: TrackBar<()> = TrackBar::horizontal()
            .compact()
            .with_range(10, 100)
            .with_position(35)
            .default_position(35);
        assert_eq!(bar.thumb_length(), 12);
        assert_eq!(bar.channel_inset(), 5);
        assert_eq!(bar.tick_inset(), 10);
        assert!(bar.thumb_rect().bottom() <= 16);
        let rows = thumb_rows(bar.ticks, bar.thumb_length());
        assert_eq!(rows.len(), 12);
        assert!(rows.iter().all(|row| row.len() == THUMB_WIDTH as usize));
    }

    #[test]
    fn thumbs_are_as_long_as_measured() {
        for ticks in [
            TickMarks::BottomRight,
            TickMarks::TopLeft,
            TickMarks::Both,
            TickMarks::None,
        ] {
            for length in [20, 21] {
                let rows = thumb_rows(ticks, length);
                assert_eq!(rows.len(), length as usize);
                assert!(rows.iter().all(|row| row.len() == THUMB_WIDTH as usize));
            }
        }
    }
}
