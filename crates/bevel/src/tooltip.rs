//! Tooltips: the delayed hint a widget shows while the pointer rests on it (Win32's
//! `TOOLTIPS_CLASS`, DESIGN.md §5.2).
//!
//! The UI tracks one hovered widget and one tooltip for the whole app. A hint waits
//! [`TooltipOptions::initial`] after the pointer enters a widget, [`TooltipOptions::reshow`]
//! when it moves from one tooled widget to another while a tooltip is showing, and hides
//! after [`TooltipOptions::autopop`]. Pressing a button, typing, turning the wheel, leaving
//! the widget, opening a menu or dragging dismisses it. The tooltip is a popup, so it can
//! extend outside the form, and its text is the widget's accessible description.
//!
//! A tooltip is plain hint text or a rich [`Tooltip`]: text lines with an optional picture
//! above or left of them. Pictures scale down to fit [`TOOLTIP_IMAGE_MAX`] in each direction,
//! and the popup is measured from the picture and the wrapped lines so placement, clamping,
//! delays and dismissal stay the same as for text tooltips. Widgets can give per-item
//! tooltips (tree nodes, list rows) and evaluate them lazily when the pointer rests on an
//! item.
//!
//! Classic and XP paint the box in code or from the theme's `COLOR_INFOBK` yellow with a
//! black frame; Vista draws its light rounded Aero Basic box from `ToolTip.Background.Normal`.
//! XP adds the soft drop shadow, as the WordPad captures show.

use std::time::Duration;

use crate::{
    app::{FormId, Ui},
    geometry::{Point, Rect, Size},
    image::{Image, ImageList},
    paint::PaintCx,
    popup::{Placement, PopupId},
    widget::WidgetId,
};

/// The Win32 defaults: the initial delay is the double-click time, the autopop delay is ten
/// times it, and moving between tools reshows after a fifth of it.
pub const DEFAULT_INITIAL_DELAY: Duration = Duration::from_millis(500);
pub const DEFAULT_RESHOW_DELAY: Duration = Duration::from_millis(100);
pub const DEFAULT_AUTOPOP_DELAY: Duration = Duration::from_millis(5000);

/// How far the tooltip's top-left corner sits right of and below the pointer hotspot. Win32
/// offsets the window by the cursor's height (16 px) plus a small gap.
pub(crate) const CURSOR_RIGHT: i32 = 2;
pub(crate) const CURSOR_DOWN: i32 = 20;

/// The largest width or height a tooltip picture is drawn at, in logical pixels. Larger
/// pictures are scaled down proportionally to fit.
pub const TOOLTIP_IMAGE_MAX: i32 = 256;

/// The widest a tooltip's text is allowed to get, in logical pixels. Longer lines wrap.
pub const TOOLTIP_MAX_WIDTH: i32 = 300;

/// Space between a tooltip picture and its text.
const IMAGE_GAP: i32 = 6;

/// Where a tooltip's picture sits relative to its text lines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TooltipImagePosition {
    /// Above the text lines, centered. This is the default.
    #[default]
    Above,
    /// Left of the text lines, vertically centered.
    Left,
}

/// The content of a tooltip: text lines with an optional picture.
///
/// The content of a tooltip: text lines with an optional picture.
///
/// A widget's plain hint is a text-only tooltip; give a widget
/// [`tooltip`](crate::widgets::Label::tooltip) (or a tree node / list row its own) for a rich one:
///
/// ```
/// # use bevel::{Image, Tooltip, TooltipImagePosition};
/// # fn content(icon: Image) {
/// let tip = Tooltip::new("readme.txt")
///     .line("1 KB · Text Document")
///     .image(icon)
///     .image_position(TooltipImagePosition::Left);
/// # let _ = tip;
/// # }
/// ```
///
/// Each line is word-wrapped by [`TooltipOptions::max_width`] when it is positive. A picture
/// can come from an `Image` (including one decoded from RGBA with [`Image::from_rgba`]) or
/// from an [`ImageList`] entry with [`image_from_list`](Self::image_from_list); it is scaled
/// down proportionally to at most [`TOOLTIP_IMAGE_MAX`] pixels wide and high.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tooltip {
    pub(crate) lines: Vec<String>,
    pub(crate) image: Option<Image>,
    pub(crate) image_position: TooltipImagePosition,
}

// `Image`'s equality is shared-pixel (pointer) equality, an equivalence relation, so a
// tooltip compares by value as its owning widgets (`TreeNode`, `ListItem`) expect.
impl Eq for Tooltip {}

impl Tooltip {
    /// A tooltip whose text is `text`; newlines start new lines.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            lines: if text.is_empty() {
                Vec::new()
            } else {
                text.lines().map(str::to_owned).collect()
            },
            ..Self::default()
        }
    }

    /// A tooltip with one entry of `lines` per text line.
    pub fn from_lines(lines: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            lines: lines.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// Adds a text line below the earlier lines.
    pub fn line(mut self, line: impl Into<String>) -> Self {
        self.lines.push(line.into());
        self
    }

    /// Sets the picture shown with the tooltip. A later call replaces it.
    pub fn with_image(mut self, image: Image) -> Self {
        self.image = Some(image);
        self
    }

    /// Sets the picture from entry `index` of `images`; an out-of-range index leaves the
    /// current picture unchanged.
    pub fn image_from_list(mut self, images: &ImageList, index: usize) -> Self {
        if let Some(image) = images.get(index) {
            self.image = Some(image.clone());
        }
        self
    }

    /// Places the picture above or left of the text (above by default).
    pub fn image_position(mut self, position: TooltipImagePosition) -> Self {
        self.image_position = position;
        self
    }

    /// The text lines, before wrapping.
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// The picture, if one is set.
    pub fn image(&self) -> Option<&Image> {
        self.image.as_ref()
    }

    /// Whether the tooltip has no lines and no picture, so nothing would show.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.image.is_none()
    }
}

impl From<&str> for Tooltip {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Tooltip {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl From<&String> for Tooltip {
    fn from(text: &String) -> Self {
        Self::new(text.as_str())
    }
}

/// Tooltip timing and wrapping, set with [`Ui::set_tooltip_options`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TooltipOptions {
    /// How long the pointer must rest on a widget before its hint appears.
    pub initial: Duration,
    /// How long the next hint waits when the pointer moves from one tooled widget to another
    /// while a tooltip is showing.
    pub reshow: Duration,
    /// How long a tooltip stays up while the pointer rests; [`Duration::ZERO`] keeps it up.
    pub autopop: Duration,
    /// Wrap long hints at this width in logical pixels. Zero uses `TOOLTIP_MAX_WIDTH`
    /// unless the hint has its own newlines. A tooltip never gets wider than that cap.
    pub max_width: i32,
}

impl Default for TooltipOptions {
    fn default() -> Self {
        Self {
            initial: DEFAULT_INITIAL_DELAY,
            reshow: DEFAULT_RESHOW_DELAY,
            autopop: DEFAULT_AUTOPOP_DELAY,
            max_width: 0,
        }
    }
}

impl TooltipOptions {
    /// The default timings: a short initial delay, reshow and autopop on.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets how long the pointer must rest before a hint appears.
    pub fn initial(mut self, initial: Duration) -> Self {
        self.initial = initial;
        self
    }

    /// Sets how long the next hint waits when moving between tooled widgets.
    pub fn reshow(mut self, reshow: Duration) -> Self {
        self.reshow = reshow;
        self
    }

    /// Sets how long a tooltip stays up while the pointer rests.
    pub fn autopop(mut self, autopop: Duration) -> Self {
        self.autopop = autopop;
        self
    }

    /// Sets the wrapping width in logical pixels (zero uses the default cap).
    pub fn max_width(mut self, width: i32) -> Self {
        self.max_width = width;
        self
    }
}

/// The hovered widget's tooltip, pending or shown.
pub(crate) struct TooltipState {
    pub widget: WidgetId,
    pub form: FormId,
    /// The content as it was when the pointer entered the widget (or node/row).
    pub content: Tooltip,
    /// The content's text lines joined with newlines.
    pub text: String,
    /// The hint split into painted lines (newlines, then [`TooltipOptions::max_width`]).
    pub lines: Vec<String>,
    /// The picture to paint, if the content has one.
    pub image: Option<Image>,
    /// Where the picture sits relative to the lines.
    pub image_position: TooltipImagePosition,
    /// The pointer in the form's client coordinates, where the tooltip anchors.
    pub point: Point,
    /// The hovered widget's rectangle in the form's client coordinates, kept clear of the
    /// tooltip when there is room.
    pub target: Rect,
    /// The open tooltip popup while it shows.
    pub popup: Option<PopupId>,
    /// When a pending hint appears.
    pub show_at: Option<web_time::Instant>,
    /// When a shown hint hides itself.
    pub hide_at: Option<web_time::Instant>,
    /// The line height for [`lines`](Self::lines).
    pub line_height: i32,
    /// The content margins (including the frame) around the content.
    pub padding: crate::theme::PartMargins,
}

/// The content a showing tooltip paints, borrowed from the UI.
pub(crate) struct TooltipContent<'a> {
    pub lines: &'a [String],
    pub image: Option<&'a Image>,
    pub image_position: TooltipImagePosition,
    pub line_height: i32,
    pub padding: crate::theme::PartMargins,
}

/// The size a tooltip picture is drawn at: its own size, scaled down proportionally to fit
/// [`TOOLTIP_IMAGE_MAX`] in both directions.
fn image_display_size(image: &Image) -> Size {
    let (width, height) = (image.width() as i32, image.height() as i32);
    let max = TOOLTIP_IMAGE_MAX.max(1);
    if width <= max && height <= max {
        return Size::new(width, height);
    }
    let scale = (max as f32 / width as f32).min(max as f32 / height as f32);
    Size::new(
        ((width as f32) * scale).round().clamp(1.0, max as f32) as i32,
        ((height as f32) * scale).round().clamp(1.0, max as f32) as i32,
    )
}

/// The measured size, line height, content margins and drawn picture size of a tooltip.
struct Measured {
    size: Size,
    line_height: i32,
    padding: crate::theme::PartMargins,
}

/// The box a tooltip's content needs, with the Classic fallback's measured padding.
fn measure<M: Send + 'static>(
    ui: &Ui<M>,
    lines: &[String],
    image: Option<&Image>,
    image_position: TooltipImagePosition,
) -> Measured {
    let font = ui.menu_font();
    let style = ui.menu_text_style();
    let line_height = crate::text::measure(font, "Xg", style)
        .height
        .max(crate::text::measure(font, "X", style).height);
    let text_width = lines
        .iter()
        .map(|line| crate::text::measure(font, line, style).width)
        .max()
        .unwrap_or(0);
    let padding = ui
        .theme
        .as_ref()
        .and_then(|theme| {
            theme
                .part("ToolTip", "Background", crate::theme::PartState::Normal)
                .map(|part| part.content_margins())
        })
        .unwrap_or(crate::theme::PartMargins {
            left: 3,
            top: 2,
            right: 3,
            bottom: 2,
        });
    let text_height = lines.len() as i32 * line_height;
    let image_size = image.map(image_display_size);
    let (content_width, content_height) = match (image_size, lines.is_empty()) {
        (Some(image), false) => match image_position {
            TooltipImagePosition::Above => (
                image.width.max(text_width),
                image.height + IMAGE_GAP + text_height,
            ),
            TooltipImagePosition::Left => (
                image.width + IMAGE_GAP + text_width,
                image.height.max(text_height),
            ),
        },
        (Some(image), true) => (image.width, image.height),
        (None, _) => (text_width, text_height),
    };
    Measured {
        size: Size::new(
            content_width + padding.left + padding.right,
            content_height + padding.top + padding.bottom,
        ),
        line_height,
        padding,
    }
}

/// Splits one source line into painted lines, wrapping at `max_width` when positive. A
/// single word wider than the wrap width is split by characters so no line gets wider.
fn push_wrapped<M: Send + 'static>(
    ui: &Ui<M>,
    source: &str,
    max_width: i32,
    lines: &mut Vec<String>,
) {
    let font = ui.menu_font();
    let style = ui.menu_text_style();
    if max_width <= 0 {
        lines.push(source.to_owned());
        return;
    }
    let width = max_width.max(1);
    let mut line = String::new();
    let fit_text =
        |font: Option<&crate::Font>, text: &str| crate::text::measure(font, text, style).width;
    for word in source.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if fit_text(font, &candidate) <= width {
            line = candidate;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        // Break an overlong word (a URL, path or run of letters) at the width cap.
        let mut piece = String::new();
        for ch in word.chars() {
            let mut next = piece.clone();
            next.push(ch);
            if !piece.is_empty() && fit_text(font, &next) > width {
                lines.push(std::mem::take(&mut piece));
            }
            piece.push(ch);
        }
        line = piece;
    }
    lines.push(line);
}

/// Splits the content's lines into the lines a tooltip paints. Explicit newlines always
/// break; each line is word-wrapped to fit the tooltip width cap.
fn wrap_lines<M: Send + 'static>(ui: &Ui<M>, source: &[String], max_width: i32) -> Vec<String> {
    let cap = if max_width <= 0 {
        TOOLTIP_MAX_WIDTH
    } else {
        max_width.min(TOOLTIP_MAX_WIDTH)
    };
    let mut lines = Vec::new();
    for line in source {
        push_wrapped(ui, line, cap, &mut lines);
    }
    lines
}

impl<M: Send + 'static> Ui<M> {
    /// Turns tooltips on or off for the whole app. Turning them off hides the one showing.
    pub fn set_tooltips_enabled(&mut self, enabled: bool) {
        self.tooltips_enabled = enabled;
        if !enabled {
            self.dismiss_tooltip();
        }
    }

    /// Whether tooltips are on (the default).
    pub fn tooltips_enabled(&self) -> bool {
        self.tooltips_enabled
    }

    /// Sets the tooltip delays and wrapping. The next hover uses the new values.
    pub fn set_tooltip_options(&mut self, options: TooltipOptions) {
        self.tooltip_options = options;
    }

    /// The tooltip timing and wrapping in use.
    pub fn tooltip_options(&self) -> TooltipOptions {
        self.tooltip_options
    }

    /// The pointer moved over `widget` at `point` (the form's client coordinates). Starts the
    /// initial or reshow delay, or keeps the tooltip showing for the same widget.
    pub(crate) fn pointer_hover(
        &mut self,
        form: FormId,
        widget: WidgetId,
        point: Point,
        now: web_time::Instant,
    ) {
        if !self.tooltips_enabled || self.menu.is_some() || self.has_non_tooltip_popup() {
            self.pointer_leave();
            return;
        }
        let Some(entry) = self.widgets.get(widget) else {
            self.pointer_leave();
            return;
        };
        let local = point - entry.rect.origin();
        let ui_font = self.ui_font().cloned();
        let style = entry.widget.base().text_style(self.ui_text_style());
        let metrics = self.metrics();
        let command_bar = self.command_bar_style;
        let target = entry
            .widget
            .tooltip_part_at(local, ui_font.as_ref(), style, &metrics, command_bar)
            .filter(|rect| !rect.is_empty())
            .map(|rect| rect.translate(entry.rect.origin()))
            .unwrap_or(entry.rect);
        let content = entry
            .widget
            .tooltip_at(local, ui_font.as_ref(), style, &metrics, command_bar)
            .filter(|tooltip| !tooltip.is_empty());
        // A disabled tool controls still show their hint in Win32; only a hidden one does not.
        let content = content.filter(|_| self.is_shown(widget));
        let Some(content) = content else {
            self.pointer_leave();
            return;
        };
        let showing = self
            .tooltip
            .as_ref()
            .is_some_and(|tooltip| tooltip.popup.is_some());
        let same = self
            .tooltip
            .as_ref()
            .is_some_and(|tooltip| tooltip.widget == widget && tooltip.content == content);
        if same {
            let (popup, active) = self.tooltip.as_ref().map_or((None, false), |tooltip| {
                (
                    tooltip.popup,
                    tooltip.popup.is_some() || tooltip.show_at.is_some(),
                )
            });
            if active {
                // Moving inside the same tool does not restart its delay. Moving to
                // another part with the same text (another row of the same list)
                // moves the showing tooltip with the pointer.
                let changed = self
                    .tooltip
                    .as_ref()
                    .is_some_and(|tooltip| tooltip.point != point || tooltip.target != target);
                if let Some(tooltip) = &mut self.tooltip {
                    tooltip.point = point;
                    tooltip.target = target;
                }
                if let Some(popup_id) = popup
                    && changed
                {
                    let size = self.popup(popup_id).map_or(Size::default(), |p| p.size);
                    let bounds = self
                        .forms
                        .get(form)
                        .map_or(Rect::new(0, 0, 10_000, 10_000), |form| {
                            Rect::from_origin_size(Point::default(), form.bounds.size())
                        });
                    let origin = place_tooltip(point, target, size, bounds);
                    if let Some(popup) = self.popups.iter_mut().find(|p| p.id == popup_id) {
                        popup.anchor = Rect::new(origin.x, origin.y, 0, 0);
                    }
                    self.request_redraw(form);
                }
                return;
            }
            // The autopop timeout hid it: it stays hidden until the pointer leaves.
            return;
        }
        self.close_tooltip_popup();
        let delay = if showing {
            self.tooltip_options.reshow
        } else {
            self.tooltip_options.initial
        };
        let lines = wrap_lines(self, content.lines(), self.tooltip_options.max_width);
        let measured = measure(self, &lines, content.image(), content.image_position);
        let text = content.lines().join("\n");
        self.tooltip = Some(TooltipState {
            widget,
            form,
            text,
            lines,
            image: content.image().cloned(),
            image_position: content.image_position,
            content,
            point,
            target,
            popup: None,
            show_at: Some(now + delay),
            hide_at: None,
            line_height: measured.line_height,
            padding: measured.padding,
        });
    }

    /// The pointer left the hovered widget (or the window), hiding any tooltip.
    pub(crate) fn pointer_leave(&mut self) {
        self.close_tooltip_popup();
        self.tooltip = None;
    }

    /// Hides the tooltip and forgets the hovered widget: a press, a key, the wheel, a menu or
    /// a drag started.
    pub(crate) fn dismiss_tooltip(&mut self) {
        self.pointer_leave();
    }

    /// Whether a popup other than the tooltip is open.
    pub(crate) fn has_non_tooltip_popup(&self) -> bool {
        self.popups
            .iter()
            .any(|popup| !matches!(popup.owner, crate::popup::PopupOwner::Tooltip))
    }

    /// Closes the tooltip's popup, if it is showing.
    pub(crate) fn close_tooltip_popup(&mut self) {
        if let Some(popup) = self
            .tooltip
            .as_mut()
            .and_then(|tooltip| tooltip.popup.take())
        {
            self.close_popups_from(popup);
        }
    }

    /// The text of the widget's tooltip (or node/row tooltip), if one is waiting or showing;
    /// lines are joined with newlines. `None` when no tooltip is pending or shown.
    pub fn tooltip_text(&self) -> Option<&str> {
        self.tooltip.as_ref().map(|tooltip| tooltip.text.as_str())
    }

    /// Whether a tooltip is showing now.
    pub fn has_tooltip(&self) -> bool {
        self.tooltip
            .as_ref()
            .is_some_and(|tooltip| tooltip.popup.is_some())
    }

    /// When the tooltip's next timer is due.
    pub(crate) fn tooltip_next(&self) -> Option<web_time::Instant> {
        let tooltip = self.tooltip.as_ref()?;
        tooltip.show_at.into_iter().chain(tooltip.hide_at).min()
    }

    /// Runs the tooltip timers due at `now`: shows a pending hint or hides an autopopped one.
    pub(crate) fn fire_tooltip_timers(&mut self, now: web_time::Instant) {
        let Some(tooltip) = self.tooltip.as_ref() else {
            return;
        };
        let hide = tooltip.hide_at.is_some_and(|when| when <= now);
        let show = tooltip.show_at.is_some_and(|when| when <= now);
        if hide {
            if let Some(tooltip) = &mut self.tooltip {
                tooltip.hide_at = None;
            }
            let popup = self
                .tooltip
                .as_mut()
                .and_then(|tooltip| tooltip.popup.take());
            if let Some(popup) = popup {
                self.close_popups_from(popup);
            }
            // Keep the state: the same widget stays quiet until the pointer leaves it.
            return;
        }
        if show {
            let Some(tooltip) = self.tooltip.as_ref() else {
                return;
            };
            let form = tooltip.form;
            let point = tooltip.point;
            let target = tooltip.target;
            let lines = tooltip.lines.clone();
            let image = tooltip.image.clone();
            let image_position = tooltip.image_position;
            let size = measure(self, &lines, image.as_ref(), image_position).size;
            let autopop = self.tooltip_options.autopop;
            let bounds = self
                .forms
                .get(form)
                .map_or(Rect::new(0, 0, 10_000, 10_000), |form| {
                    Rect::from_origin_size(Point::default(), form.bounds.size())
                });
            let origin = place_tooltip(point, target, size, bounds);
            let anchor = Rect::new(origin.x, origin.y, 0, 0);
            let popup = self.push_popup(
                form,
                anchor,
                Placement::Tooltip,
                size,
                crate::popup::PopupOwner::Tooltip,
            );
            let Some(tooltip) = &mut self.tooltip else {
                return;
            };
            tooltip.show_at = None;
            tooltip.popup = Some(popup);
            tooltip.hide_at = (!autopop.is_zero()).then(|| now + autopop);
        }
    }

    /// The content a showing tooltip paints.
    pub(crate) fn tooltip_content(&self) -> Option<TooltipContent<'_>> {
        let tooltip = self.tooltip.as_ref()?;
        tooltip.popup?;
        Some(TooltipContent {
            lines: &tooltip.lines,
            image: tooltip.image.as_ref(),
            image_position: tooltip.image_position,
            line_height: tooltip.line_height,
            padding: tooltip.padding,
        })
    }
}

/// Chooses the tooltip's top-left corner so it stays inside `bounds`, avoids covering the
/// hovered widget when there is room, and never covers the pointer hotspot.
fn place_tooltip(point: Point, target: Rect, size: Size, bounds: Rect) -> Point {
    let intersects = |a: Rect, b: Rect| {
        a.x < b.right() && a.right() > b.x && a.y < b.bottom() && a.bottom() > b.y
    };
    let pointer = Rect::new(point.x - 2, point.y - 2, 5, 5);
    let clamp_x = |x: i32| {
        if size.width >= bounds.width {
            bounds.x
        } else {
            x.min(bounds.right() - size.width).max(bounds.x)
        }
    };
    let clamp_y = |y: i32| {
        if size.height >= bounds.height {
            bounds.y
        } else {
            y.min(bounds.bottom() - size.height).max(bounds.y)
        }
    };
    let rect_at = |x: i32, y: i32| Rect::from_origin_size(Point::new(clamp_x(x), clamp_y(y)), size);
    let pointer_candidates = [
        (point.x + CURSOR_RIGHT, point.y + CURSOR_DOWN),
        (point.x - size.width - CURSOR_RIGHT, point.y + CURSOR_DOWN),
        (point.x + CURSOR_RIGHT, point.y - size.height - 4),
        (
            point.x - size.width - CURSOR_RIGHT,
            point.y - size.height - 4,
        ),
    ];
    // A large part (a whole canvas or a tall cell) cannot be avoided while staying
    // next to the pointer: stand beside the pointer instead.
    if target.height > 32 {
        for (x, y) in pointer_candidates {
            let rect = rect_at(x, y);
            if !intersects(rect, pointer) {
                return rect.origin();
            }
        }
    }
    // First, candidates beside the hovered part (below/above/right/left), clear of both
    // the part and the pointer.
    let side_y = point.y - size.height / 2;
    for (x, y) in [
        (
            point.x + CURSOR_RIGHT,
            (target.bottom() + 2).max(point.y + CURSOR_DOWN),
        ),
        (point.x + CURSOR_RIGHT, target.y - size.height - 2),
        (target.right() + 4, side_y),
        (target.x - size.width - 4, side_y),
    ] {
        let rect = rect_at(x, y);
        if !intersects(rect, target) && !intersects(rect, pointer) {
            return rect.origin();
        }
    }
    // Otherwise stay near the pointer but on whichever side keeps the pointer visible.
    for (x, y) in pointer_candidates {
        let rect = rect_at(x, y);
        if !intersects(rect, pointer) {
            return rect.origin();
        }
    }
    // Last resort: the original below-right anchor; placement slides it into bounds.
    Point::new(point.x + CURSOR_RIGHT, point.y + CURSOR_DOWN)
}

/// Paints a tooltip's content into `cx.rect`. The popup's size was measured from this
/// content.
pub(crate) fn paint(cx: &mut PaintCx<'_>, content: &TooltipContent<'_>) {
    let rect = cx.rect;
    let style = cx.menu_style();
    let shadow = cx.metrics().tooltip_shadow.max(0);
    if shadow > 0 {
        // The same measured ramp as a menu's shadow: 113, 84, 43, 14, 3 over white.
        let alphas = [113u8, 84, 43, 14, 3];
        for d in 0..shadow {
            let alpha = alphas[(d as usize).min(alphas.len() - 1)];
            let color = crate::color::Color::new(0, 0, 0, alpha);
            cx.list().fill_rect(
                Rect::new(rect.right() + d, rect.y + shadow, 1, rect.height),
                color,
            );
            cx.list().fill_rect(
                Rect::new(rect.x + shadow, rect.bottom() + d, rect.width - shadow, 1),
                color,
            );
        }
    }
    let scheme = cx.scheme;
    if !cx.nine_slice_named("ToolTip.Background.Normal", rect) {
        cx.list().fill_rect(rect, scheme.info_background);
        cx.frame_rect(rect, scheme.window_frame);
    } else if let (Some(top), Some(bottom)) =
        (cx.role_color("window"), cx.role_color("tooltip_bottom"))
    {
        // Vista Basic's light vertical gradient. The atlas part supplies the rounded frame;
        // the fill is drawn row by row so a scheme change recolors it without a new texture.
        let area = rect.inset(1);
        let height = area.height.max(1) - 1;
        let mix =
            |a: u8, b: u8, t: f32| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        for y in area.y..area.bottom() {
            let t = if height == 0 {
                0.0
            } else {
                (y - area.y) as f32 / height as f32
            };
            let color = crate::color::Color::new(
                mix(top.r, bottom.r, t),
                mix(top.g, bottom.g, t),
                mix(top.b, bottom.b, t),
                0xff,
            );
            cx.list()
                .fill_rect(Rect::new(area.x, y, area.width, 1), color);
        }
    }
    let padding = content.padding;
    let text_height = content.lines.len() as i32 * content.line_height;
    let image_size = content.image.map(image_display_size);
    let (image_rect, text_origin) = layout_content(
        rect,
        padding,
        text_height,
        content.lines.is_empty(),
        image_size,
        content.image_position,
    );
    if let (Some(image), Some(image_rect)) = (content.image, image_rect) {
        cx.image(image_rect, image);
    }
    let color = cx.text_color_named("ToolTip.Background.Normal", scheme.info_text);
    for (i, line) in content.lines.iter().enumerate() {
        cx.text(
            Point::new(
                text_origin.x,
                text_origin.y + i as i32 * content.line_height,
            ),
            line,
            color,
            style,
            None,
        );
    }
}

/// Where the picture and text block go inside `rect`.
fn layout_content(
    rect: Rect,
    padding: crate::theme::PartMargins,
    text_height: i32,
    no_lines: bool,
    image_size: Option<Size>,
    image_position: TooltipImagePosition,
) -> (Option<Rect>, Point) {
    let inner_x = rect.x + padding.left;
    let inner_y = rect.y + padding.top;
    let inner_width = (rect.width - padding.left - padding.right).max(0);
    let inner_height = (rect.height - padding.top - padding.bottom).max(0);
    match image_size {
        Some(image) if !no_lines => match image_position {
            TooltipImagePosition::Above => {
                let image_rect = Rect::new(
                    inner_x + (inner_width - image.width) / 2,
                    inner_y,
                    image.width,
                    image.height,
                );
                let text_origin = Point::new(inner_x, inner_y + image.height + IMAGE_GAP);
                (Some(image_rect), text_origin)
            }
            TooltipImagePosition::Left => {
                let content_height = image.height.max(text_height);
                let image_rect = Rect::new(
                    inner_x,
                    inner_y + (content_height - image.height) / 2,
                    image.width,
                    image.height,
                );
                let text_origin = Point::new(
                    inner_x + image.width + IMAGE_GAP,
                    inner_y + (content_height - text_height) / 2,
                );
                (Some(image_rect), text_origin)
            }
        },
        Some(image) => {
            let image_rect = Rect::new(
                inner_x + (inner_width - image.width) / 2,
                inner_y + (inner_height - image.height) / 2,
                image.width,
                image.height,
            );
            let text_origin = Point::new(inner_x, inner_y);
            (Some(image_rect), text_origin)
        }
        None => (None, Point::new(inner_x, inner_y)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fit_the_cap_without_distortion() {
        let small = Image::from_rgba(20, 10, vec![0; 20 * 10 * 4]).unwrap();
        assert_eq!(image_display_size(&small), Size::new(20, 10));
        let wide = Image::from_rgba(512, 128, vec![0; 512 * 128 * 4]).unwrap();
        assert_eq!(image_display_size(&wide), Size::new(256, 64));
        let tall = Image::from_rgba(64, 512, vec![0; 64 * 512 * 4]).unwrap();
        assert_eq!(image_display_size(&tall), Size::new(32, 256));
    }

    #[test]
    fn tooltip_lines_split_newlines_and_add_lines() {
        let tip = Tooltip::new("Title\nBody").line("Footer");
        assert_eq!(tip.lines(), ["Title", "Body", "Footer"]);
        assert!(!tip.is_empty());
        assert!(Tooltip::new("").is_empty());
        assert_eq!(Tooltip::new("One").lines(), ["One"]);
    }
}
