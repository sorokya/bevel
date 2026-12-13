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
//! Classic paints the box in code from `COLOR_INFOBK`/`COLOR_INFOTEXT`; XP and Vista draw a
//! `ToolTip.Background.Normal` part from their atlases. XP adds the soft drop shadow, Vista
//! draws its light rounded Aero Basic box.

use std::time::Duration;

use crate::{
    app::{FormId, Ui},
    geometry::{Point, Rect, Size},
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

/// Tooltip timing and wrapping, set with [`Ui::set_tooltip_options`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooltipOptions {
    /// How long the pointer must rest on a widget before its hint appears.
    pub initial: Duration,
    /// How long the next hint waits when the pointer moves from one tooled widget to another
    /// while a tooltip is showing.
    pub reshow: Duration,
    /// How long a tooltip stays up while the pointer rests; [`Duration::ZERO`] keeps it up.
    pub autopop: Duration,
    /// Wrap long hints at this width in logical pixels. Zero keeps one line unless the hint
    /// has its own newlines.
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

/// The hovered widget's tooltip, pending or shown.
pub(crate) struct TooltipState {
    pub widget: WidgetId,
    pub form: FormId,
    /// The hint as it was when the pointer entered the widget.
    pub text: String,
    /// The hint split into painted lines (newlines, then [`TooltipOptions::max_width`]).
    pub lines: Vec<String>,
    /// The pointer in the form's client coordinates, where the tooltip anchors.
    pub point: Point,
    /// The open tooltip popup while it shows.
    pub popup: Option<PopupId>,
    /// When a pending hint appears.
    pub show_at: Option<web_time::Instant>,
    /// When a shown hint hides itself.
    pub hide_at: Option<web_time::Instant>,
    /// The line height for [`lines`](Self::lines).
    pub line_height: i32,
    /// The content margins (including the frame) around the text.
    pub padding: crate::theme::PartMargins,
}

/// The box a tooltip's text needs for `lines`, with the Classic fallback's measured padding.
fn measure<M: Send + 'static>(
    ui: &Ui<M>,
    lines: &[String],
) -> (Size, i32, crate::theme::PartMargins) {
    let font = ui.menu_font();
    let style = ui.menu_text_style();
    let line_height = crate::text::measure(font, "Xg", style)
        .height
        .max(crate::text::measure(font, "X", style).height);
    let width = lines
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
    let height = (lines.len() as i32).max(1) * line_height;
    (
        Size::new(
            width + padding.left + padding.right,
            height + padding.top + padding.bottom,
        ),
        line_height,
        padding,
    )
}

/// Splits `text` into the lines a tooltip paints. Explicit newlines always break; with a
/// positive `max_width` each line is word-wrapped to fit it.
fn wrap<M: Send + 'static>(ui: &Ui<M>, text: &str, max_width: i32) -> Vec<String> {
    let font = ui.menu_font();
    let style = ui.menu_text_style();
    let mut lines = Vec::new();
    for source in text.lines() {
        if max_width <= 0 {
            lines.push(source.to_owned());
            continue;
        }
        let width = max_width.max(1);
        let mut line = String::new();
        for word in source.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && crate::text::measure(font, &candidate, style).width > width {
                lines.push(std::mem::take(&mut line));
                line.push_str(word);
            } else {
                line = candidate;
            }
        }
        lines.push(line);
    }
    if lines.is_empty() {
        lines.push(String::new());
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
        let hint = entry
            .widget
            .hint_at(local, ui_font.as_ref(), style, &metrics, command_bar)
            .filter(|hint| !hint.is_empty())
            .map(str::to_owned);
        // A disabled tool controls still show their hint in Win32; only a hidden one does not.
        let text = hint.filter(|_| self.is_shown(widget));
        let Some(text) = text else {
            self.pointer_leave();
            return;
        };
        let showing = self
            .tooltip
            .as_ref()
            .is_some_and(|tooltip| tooltip.popup.is_some());
        if let Some(tooltip) = &mut self.tooltip
            && tooltip.widget == widget
            && tooltip.text == text
        {
            if tooltip.popup.is_some() || tooltip.show_at.is_some() {
                // Moving inside the same tool does not restart its delay or move it.
                if tooltip.popup.is_none() {
                    tooltip.point = point;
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
        let lines = wrap(self, &text, self.tooltip_options.max_width);
        let (_, line_height, padding) = measure(self, &lines);
        self.tooltip = Some(TooltipState {
            widget,
            form,
            text,
            lines,
            point,
            popup: None,
            show_at: Some(now + delay),
            hide_at: None,
            line_height,
            padding,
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

    /// The hint of the widget the pointer is over, if a tooltip is waiting or showing.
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
            let lines = tooltip.lines.clone();
            let size = measure(self, &lines).0;
            let autopop = self.tooltip_options.autopop;
            let anchor = Rect::new(point.x + CURSOR_RIGHT, point.y + CURSOR_DOWN, 0, 0);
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

    /// The lines a showing tooltip paints, with their line height and padding.
    pub(crate) fn tooltip_content(&self) -> Option<(&[String], i32, crate::theme::PartMargins)> {
        let tooltip = self.tooltip.as_ref()?;
        tooltip.popup?;
        Some((&tooltip.lines, tooltip.line_height, tooltip.padding))
    }
}

/// Paints a tooltip's text into `cx.rect`. The popup's size was measured from these lines.
pub(crate) fn paint(
    cx: &mut PaintCx<'_>,
    lines: &[String],
    line_height: i32,
    padding: crate::theme::PartMargins,
) {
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
        cx.frame_rect(rect, crate::color::Color::rgb(0x000000));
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
    let color = cx.text_color_named("ToolTip.Background.Normal", scheme.info_text);
    let mut y = rect.y + padding.top;
    for line in lines {
        cx.text(
            Point::new(rect.x + padding.left, y),
            line,
            color,
            style,
            None,
        );
        y += line_height;
    }
}
