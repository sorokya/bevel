//! `Canvas`: a widget the app draws on (VCL `TPaintBox` with a `TCanvas`, GDI calls).

use std::fmt;

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    image::Image,
    input::{GesturePhase, KeyEvent, Modifiers, MouseButtons, MouseEvent, MouseKind},
    paint::PaintCx,
    text::{Font, TextStyle},
    theme::classic::Edge,
    widget::{
        Accessible, Base, Cursor, EventCx, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
};

/// A 3D edge drawn with [`Drawing::edge`], in the scheme's colors (Win32 `DrawEdge`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum EdgeStyle {
    /// Two pixels, light at the top left: a button (`EDGE_RAISED`).
    #[default]
    Raised,
    /// Two pixels, dark at the top left: an edit box (`EDGE_SUNKEN`).
    Sunken,
    /// A groove: group boxes and separators (`EDGE_ETCHED`).
    Etched,
    /// One pixel, light at the top left (VCL's `bvRaised`).
    RaisedThin,
    /// One pixel, dark at the top left (VCL's `bvLowered`).
    SunkenThin,
}

impl EdgeStyle {
    fn edge(self) -> Edge {
        match self {
            Self::Raised => Edge::Raised,
            Self::Sunken => Edge::Sunken,
            Self::Etched => Edge::Etched,
            Self::RaisedThin => Edge::RaisedThin,
            Self::SunkenThin => Edge::SunkenThin,
        }
    }
}

#[derive(Debug, Clone)]
enum Command {
    Fill(Rect, Color),
    Frame(Rect, Color),
    Line(Point, Point, Color),
    Text(Point, String, Color, bool),
    /// Text in an app-supplied face and point size (GDI `SelectObject` then `TextOut`).
    TextFont {
        at: Point,
        text: String,
        color: Color,
        font: Font,
        size: u16,
        bold: bool,
    },
    Image(Rect, Image, Rect),
    Edge(Rect, EdgeStyle),
    PushClip(Rect),
    PopClip,
}

/// Records drawing for a [`Canvas`]: see [`Canvas::draw`]. Coordinates are the canvas's
/// logical pixels from its top-left corner; everything is clipped to the canvas.
#[derive(Debug, Default)]
pub struct Drawing {
    commands: Vec<Command>,
    clips: usize,
}

impl Drawing {
    /// Fills `rect` (GDI `FillRect`: the right and bottom edges are outside).
    pub fn fill_rect(&mut self, rect: Rect, color: Color) -> &mut Self {
        self.commands.push(Command::Fill(rect, color));
        self
    }

    /// Draws a one-pixel border just inside `rect` (GDI `FrameRect`).
    pub fn frame_rect(&mut self, rect: Rect, color: Color) -> &mut Self {
        self.commands.push(Command::Frame(rect, color));
        self
    }

    /// A rectangle with a one-pixel `border` filled with `fill` (GDI `Rectangle` with a
    /// solid pen and brush).
    pub fn rectangle(&mut self, rect: Rect, border: Color, fill: Color) -> &mut Self {
        self.fill_rect(rect, fill).frame_rect(rect, border)
    }

    /// A plain color swatch: `rect` filled with `color` and a one-pixel contrasting
    /// border from [`Color::swatch_border`]. The same look as a property grid color row.
    pub fn color_swatch(&mut self, rect: Rect, color: Color) -> &mut Self {
        self.fill_rect(rect, color)
            .frame_rect(rect, color.swatch_border())
    }

    /// A one-pixel line from `from` up to `to`, which is not drawn (GDI `MoveTo` and
    /// `LineTo`): lines drawn end to end don't overlap.
    pub fn line(&mut self, from: Point, to: Point, color: Color) -> &mut Self {
        self.commands.push(Command::Line(from, to, color));
        self
    }

    /// Sets one pixel (GDI `SetPixel`).
    pub fn pixel(&mut self, at: Point, color: Color) -> &mut Self {
        self.fill_rect(Rect::new(at.x, at.y, 1, 1), color)
    }

    /// Draws `text` on one line with its cell's top-left corner at `at`, in the UI font,
    /// over what is there (GDI `TextOut` with a transparent background).
    pub fn text(&mut self, at: Point, text: impl Into<String>, color: Color) -> &mut Self {
        self.commands
            .push(Command::Text(at, text.into(), color, false));
        self
    }

    /// [`text`](Self::text) in bold.
    pub fn bold_text(&mut self, at: Point, text: impl Into<String>, color: Color) -> &mut Self {
        self.commands
            .push(Command::Text(at, text.into(), color, true));
        self
    }

    /// Draws `text` on one line in `font` at `size` points with its cell's top-left corner at
    /// `at` (GDI's `SelectObject` followed by `TextOut`). `bold` selects a bold strike when
    /// the face has one, as [`Ui::text_size_with`](crate::Ui::text_size_with) measures.
    pub fn text_with(
        &mut self,
        at: Point,
        text: impl Into<String>,
        color: Color,
        font: &Font,
        size: u16,
        bold: bool,
    ) -> &mut Self {
        self.commands.push(Command::TextFont {
            at,
            text: text.into(),
            color,
            font: font.clone(),
            size,
            bold,
        });
        self
    }

    /// Draws `image` at its own size with its top-left corner at `at` (`Canvas.Draw`).
    pub fn image(&mut self, at: Point, image: &Image) -> &mut Self {
        let source = Rect::from_origin_size(Point::default(), image.size());
        self.image_part(source.translate(at), image, source)
    }

    /// Draws `image` stretched over `dest` (`Canvas.StretchDraw`), nearest neighbor.
    pub fn image_stretched(&mut self, dest: Rect, image: &Image) -> &mut Self {
        let source = Rect::from_origin_size(Point::default(), image.size());
        self.image_part(dest, image, source)
    }

    /// Draws the part `source` of `image` (image pixels) stretched over `dest`
    /// (`Canvas.CopyRect`): one tile of a tile sheet, say.
    pub fn image_part(&mut self, dest: Rect, image: &Image, source: Rect) -> &mut Self {
        self.commands
            .push(Command::Image(dest, image.clone(), source));
        self
    }

    /// Draws a 3D edge just inside `rect`.
    pub fn edge(&mut self, rect: Rect, style: EdgeStyle) -> &mut Self {
        self.commands.push(Command::Edge(rect, style));
        self
    }

    /// Clips what follows to `rect` as well, until the matching
    /// [`pop_clip`](Self::pop_clip).
    pub fn push_clip(&mut self, rect: Rect) -> &mut Self {
        self.clips += 1;
        self.commands.push(Command::PushClip(rect));
        self
    }

    /// Ends the last [`push_clip`](Self::push_clip). Unmatched pops are ignored.
    pub fn pop_clip(&mut self) -> &mut Self {
        if self.clips > 0 {
            self.clips -= 1;
            self.commands.push(Command::PopClip);
        }
        self
    }
}

type MouseHandler<M> = Box<dyn Fn(MouseEvent) -> Option<M>>;
type KeyHandler<M> = Box<dyn Fn(&KeyEvent) -> Option<M>>;
type ResizeHandler<M> = Box<dyn Fn(Size) -> M>;
type FilesHandler<M> = Box<dyn Fn(&[crate::DroppedFile]) -> Option<M>>;
type FilesAtHandler<M> = Box<dyn Fn(Point, &[crate::DroppedFile]) -> Option<M>>;
type TooltipHandler = Box<dyn Fn(Point) -> Option<crate::tooltip::Tooltip>>;

/// Mouse and key input turned into the app's messages: shared by Canvas and Viewport.
pub(crate) struct Input<M> {
    pub focusable: bool,
    pub on_mouse: Option<MouseHandler<M>>,
    pub on_key: Option<KeyHandler<M>>,
    pub on_resize: Option<ResizeHandler<M>>,
    pub on_files_dropped: Option<FilesHandler<M>>,
    pub on_files_dropped_at: Option<FilesAtHandler<M>>,
    pub on_tooltip: Option<TooltipHandler>,
    /// The size last reported to `on_resize`.
    reported: Option<Size>,
    buttons: MouseButtons,
    /// Where the mouse last was, for wheel events.
    pointer: Point,
}

impl<M> Default for Input<M> {
    fn default() -> Self {
        Self {
            focusable: false,
            on_mouse: None,
            on_key: None,
            on_resize: None,
            on_files_dropped: None,
            on_files_dropped_at: None,
            on_tooltip: None,
            reported: None,
            buttons: MouseButtons::default(),
            pointer: Point::default(),
        }
    }
}

impl<M> Input<M> {
    pub fn wants(&self) -> Wants {
        Wants {
            arrows: self.on_key.is_some(),
            keys_first: self.on_key.is_some(),
            ..Wants::default()
        }
    }

    fn send(
        &self,
        kind: MouseKind,
        position: Point,
        modifiers: Modifiers,
        clicks: u8,
        cx: &mut EventCx<'_, M>,
    ) {
        let Some(handler) = &self.on_mouse else {
            return;
        };
        let mouse = MouseEvent {
            kind,
            position,
            buttons: self.buttons,
            modifiers,
            clicks,
        };
        if let Some(message) = handler(mouse) {
            cx.emit(message);
        }
    }

    pub fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        self.pointer = event.position;
        let kind = match event.kind {
            PointerKind::Down => {
                self.buttons.set(event.button, true);
                MouseKind::Down(event.button)
            }
            PointerKind::Up => {
                self.buttons.set(event.button, false);
                MouseKind::Up(event.button)
            }
            PointerKind::Move => MouseKind::Move,
            PointerKind::Enter => MouseKind::Enter,
            PointerKind::Leave => MouseKind::Leave,
        };
        let modifiers = Modifiers {
            shift: event.shift,
            ctrl: event.ctrl,
            alt: event.alt,
            logo: event.logo,
        };
        self.send(kind, event.position, modifiers, event.clicks, cx);
    }

    pub fn wheel(&mut self, wheel: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        if self.on_mouse.is_none() {
            return false;
        }
        let kind = if wheel.horizontal {
            MouseKind::HorizontalWheel(wheel.lines)
        } else {
            MouseKind::Wheel(wheel.lines)
        };
        self.send(kind, self.pointer, wheel.modifiers, 0, cx);
        true
    }

    pub fn pixel_scroll(
        &mut self,
        dx: f64,
        dy: f64,
        source: crate::input::ScrollSource,
        modifiers: Modifiers,
        cx: &mut EventCx<'_, M>,
    ) -> bool {
        if self.on_mouse.is_none() {
            return false;
        }
        self.send(
            MouseKind::WheelPixels {
                x: dx,
                y: dy,
                source,
            },
            self.pointer,
            modifiers,
            0,
            cx,
        );
        true
    }

    pub fn zoom(
        &mut self,
        delta: f64,
        phase: GesturePhase,
        modifiers: Modifiers,
        cx: &mut EventCx<'_, M>,
    ) -> bool {
        if self.on_mouse.is_none() {
            return false;
        }
        self.send(
            MouseKind::Zoom { delta, phase },
            self.pointer,
            modifiers,
            0,
            cx,
        );
        true
    }

    /// Sends `on_resize` if the widget's laid-out size isn't the one last reported.
    pub fn after_layout(&mut self, size: Size, cx: &mut EventCx<'_, M>) {
        if let Some(handler) = &self.on_resize
            && self.reported != Some(size)
        {
            self.reported = Some(size);
            cx.emit(handler(size));
        }
    }

    pub fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        let Some(handler) = &self.on_key else {
            return false;
        };
        let Some(message) = handler(event) else {
            return false;
        };
        cx.emit(message);
        // Alt+letter still reaches mnemonics and the menu bar, as on Windows: a control sees
        // WM_SYSKEYDOWN, but WM_SYSCHAR goes on to DefWindowProc and the menu.
        let m = event.modifiers;
        !(m.alt && !m.ctrl && !m.logo && matches!(event.key, crate::input::Key::Char(_)))
    }
}

/// A widget the app draws on with GDI-style calls (VCL's `TPaintBox`).
///
/// bevel keeps the drawing and repaints it whenever it needs to, so the app draws only when
/// its content changes: in `update`, `ui[canvas].draw(|d| { … })`. Mouse input arrives as
/// messages from [`on_mouse`](Self::on_mouse), keys from [`on_key`](Self::on_key) while
/// the canvas has the focus (it takes the focus only if [`focusable`](Self::focusable)).
pub struct Canvas<M> {
    base: Base,
    drawing: Drawing,
    color: Option<Color>,
    input: Input<M>,
}

impl<M> fmt::Debug for Canvas<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Canvas")
            .field("bounds", &self.base.bounds)
            .field("commands", &self.drawing.commands.len())
            .finish()
    }
}

impl<M> Default for Canvas<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> Canvas<M> {
    /// An empty, transparent 105 × 105 canvas (`TPaintBox`'s default size).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Canvas, Color, Rect, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let canvas = ui.form().add(Canvas::new());
    /// ui[canvas].draw(|d| {
    ///     d.fill_rect(Rect::new(0, 0, 100, 100), Color::rgb(0xffffff));
    /// });
    /// # }
    /// ```
    pub fn new() -> Self {
        Self {
            base: Base::with_size(105, 105),
            drawing: Drawing::default(),
            color: None,
            input: Input::default(),
        }
    }

    common_widget_methods!();

    /// Fills the canvas with `color` under the drawing. Without one the canvas is
    /// transparent: its parent shows where nothing is drawn.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Lets the canvas take the keyboard focus, by clicking it or with Tab.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.input.focusable = focusable;
        self
    }

    /// The pointer shape shown over the canvas. Change it from `update` with
    /// [`set_cursor`](Self::set_cursor) as the active tool changes.
    pub fn cursor(mut self, cursor: Cursor) -> Self {
        self.base.cursor = Some(cursor);
        self
    }

    /// Changes the canvas's pointer shape without sending a message.
    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.base.cursor = Some(cursor);
    }

    /// Sends a message for mouse input (every button, moves, the wheel); `None` sends
    /// nothing. While a button is held the canvas gets every move, even outside it.
    pub fn on_mouse(mut self, handler: impl Fn(MouseEvent) -> Option<M> + 'static) -> Self {
        self.input.on_mouse = Some(Box::new(handler));
        self
    }

    /// Sends a message for keys while the canvas has the focus, arrows included. Tab still
    /// moves the focus, Enter and Esc still press a dialog's buttons, and Alt+letter still
    /// opens the menu or reaches the control with that mnemonic after the handler sees it.
    pub fn on_key(mut self, handler: impl Fn(&KeyEvent) -> Option<M> + 'static) -> Self {
        self.input.on_key = Some(Box::new(handler));
        self
    }

    /// Asks `handler` for the pointer tooltip while the pointer rests on the canvas. `None`
    /// falls back to the widget's hint or tooltip.
    pub fn on_tooltip(
        mut self,
        handler: impl Fn(Point) -> Option<crate::tooltip::Tooltip> + 'static,
    ) -> Self {
        self.input.on_tooltip = Some(Box::new(handler));
        self
    }

    /// Sends a message with the canvas's size when it is first laid out and whenever the
    /// layout changes it (VCL `OnResize`), before the next frame is drawn.
    pub fn on_resize(mut self, handler: impl Fn(Size) -> M + 'static) -> Self {
        self.input.on_resize = Some(Box::new(handler));
        self
    }

    /// Sends a message when files are dropped on the canvas: paths on the desktop, names and
    /// bytes in the browser. A handler also makes the canvas a drop target.
    pub fn on_files_dropped(
        mut self,
        handler: impl Fn(&[crate::DroppedFile]) -> Option<M> + 'static,
    ) -> Self {
        self.input.on_files_dropped = Some(Box::new(handler));
        self
    }

    /// Sends a message when files are dropped on the canvas, with the drop point in the
    /// canvas's own coordinates. Like [`on_files_dropped`](Self::on_files_dropped), a
    /// handler makes the canvas a drop target; when both are set this one is used.
    pub fn on_files_dropped_at(
        mut self,
        handler: impl Fn(Point, &[crate::DroppedFile]) -> Option<M> + 'static,
    ) -> Self {
        self.input.on_files_dropped_at = Some(Box::new(handler));
        self
    }

    /// Replaces the drawing with what `draw` records, and repaints.
    pub fn draw(&mut self, draw: impl FnOnce(&mut Drawing)) {
        self.drawing = Drawing::default();
        draw(&mut self.drawing);
    }

    /// Adds to the drawing, over what is there.
    pub fn draw_more(&mut self, draw: impl FnOnce(&mut Drawing)) {
        draw(&mut self.drawing);
    }

    /// Erases the drawing.
    pub fn clear(&mut self) {
        self.drawing = Drawing::default();
    }

    /// Sets the color under the drawing, or `None` for a transparent canvas.
    pub fn set_color(&mut self, color: Option<Color>) {
        self.color = color;
    }
}

/// Paints a recorded [`Drawing`] into `area`, translated to its top-left corner and clipped
/// to it. Used by [`Canvas`] and by widgets that show a drawing in a popup panel.
pub(crate) fn paint_drawing(
    cx: &mut PaintCx<'_>,
    area: Rect,
    drawing: &Drawing,
    color: Option<Color>,
) {
    let origin = area.origin();
    cx.list().push_clip(area);
    if let Some(color) = color {
        cx.list().fill_rect(area, color);
    }
    let mut clips = 0;
    for command in &drawing.commands {
        match command {
            Command::Fill(rect, color) => cx.list().fill_rect(rect.translate(origin), *color),
            Command::Frame(rect, color) => frame(cx, rect.translate(origin), *color),
            Command::Line(from, to, color) => {
                line(cx, *from + origin, *to + origin, *color);
            }
            Command::Text(at, text, color, bold) => {
                let style = TextStyle {
                    bold: *bold,
                    ..cx.ui_style()
                };
                cx.text(*at + origin, text, *color, style, None);
            }
            Command::TextFont {
                at,
                text,
                color,
                font,
                size,
                bold,
            } => {
                let at = *at + origin;
                let (text, color, size, bold) = (text.as_str(), *color, *size, *bold);
                cx.with_widget_font(Some(font), Some(size), |cx| {
                    let style = TextStyle {
                        bold,
                        ..cx.ui_style()
                    };
                    cx.text(at, text, color, style, None);
                });
            }
            Command::Image(dest, image, source) => {
                cx.image_part(dest.translate(origin), image, *source, Color::rgb(0xffffff));
            }
            Command::Edge(rect, style) => cx.edge(rect.translate(origin), style.edge()),
            Command::PushClip(rect) => {
                clips += 1;
                cx.list().push_clip(rect.translate(origin));
            }
            Command::PopClip => {
                clips -= 1;
                cx.list().pop_clip();
            }
        }
    }
    for _ in 0..clips {
        cx.list().pop_clip();
    }
    cx.list().pop_clip();
}

impl<M: 'static> WidgetImpl<M> for Canvas<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Image,
            name: String::new(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        self.input.focusable
    }

    fn wants(&self) -> Wants {
        self.input.wants()
    }

    fn wants_all_buttons(&self) -> bool {
        self.input.on_mouse.is_some()
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        paint_drawing(cx, rect, &self.drawing, self.color);
        if self.input.focusable && cx.focused {
            cx.focus_rect(rect.inset(1));
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        self.input.pointer(event, cx);
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        self.input.wheel(event, cx)
    }

    fn pixel_scroll(
        &mut self,
        dx: f64,
        dy: f64,
        source: crate::input::ScrollSource,
        modifiers: Modifiers,
        cx: &mut EventCx<'_, M>,
    ) -> bool {
        self.input.pixel_scroll(dx, dy, source, modifiers, cx)
    }

    fn zoom(
        &mut self,
        delta: f64,
        phase: GesturePhase,
        modifiers: Modifiers,
        cx: &mut EventCx<'_, M>,
    ) -> bool {
        self.input.zoom(delta, phase, modifiers, cx)
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        self.input.key(event, cx)
    }

    fn reports_size(&self) -> bool {
        self.input.on_resize.is_some()
    }

    fn accepts_files(&self) -> bool {
        self.input.on_files_dropped.is_some() || self.input.on_files_dropped_at.is_some()
    }

    fn files_dropped(
        &mut self,
        files: &[crate::DroppedFile],
        point: Point,
        cx: &mut EventCx<'_, M>,
    ) {
        let message = if let Some(handler) = &self.input.on_files_dropped_at {
            handler(point, files)
        } else if let Some(handler) = &self.input.on_files_dropped {
            handler(files)
        } else {
            None
        };
        if let Some(message) = message {
            cx.emit(message);
        }
    }

    fn after_layout(&mut self, cx: &mut EventCx<'_, M>) {
        let size = self.base.size();
        self.input.after_layout(size, cx);
    }

    fn tooltip_at(
        &self,
        point: Point,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &crate::theme::ThemeMetrics,
        command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<crate::tooltip::Tooltip> {
        if let Some(handler) = &self.input.on_tooltip
            && let Some(tooltip) = handler(point).filter(|tooltip| !tooltip.is_empty())
        {
            return Some(tooltip);
        }
        if let Some(tooltip) = &self.base.tooltip
            && !tooltip.is_empty()
        {
            return Some(tooltip.clone());
        }
        self.hint_at_owned(point, font, style, metrics, command_bar)
            .filter(|hint| !hint.is_empty())
            .map(crate::tooltip::Tooltip::new)
    }
}

impl<M: 'static> Widget<M> for Canvas<M> {}

/// A one-pixel frame just inside `rect`.
fn frame(cx: &mut PaintCx<'_>, rect: Rect, color: Color) {
    if rect.width <= 0 || rect.height <= 0 {
        return;
    }
    let list = cx.list();
    list.fill_rect(Rect::new(rect.x, rect.y, rect.width, 1), color);
    list.fill_rect(Rect::new(rect.x, rect.bottom() - 1, rect.width, 1), color);
    list.fill_rect(Rect::new(rect.x, rect.y, 1, rect.height), color);
    list.fill_rect(Rect::new(rect.right() - 1, rect.y, 1, rect.height), color);
}

fn line(cx: &mut PaintCx<'_>, from: Point, to: Point, color: Color) {
    let list = cx.list();
    for span in line_spans(from, to) {
        list.fill_rect(span, color);
    }
}

/// The pixels of a line from `from` to `to`, excluding `to` (Bresenham, as GDI's `LineTo`
/// draws one-pixel cosmetic pens), merged into runs: one rectangle per row or column.
pub(crate) fn line_spans(from: Point, to: Point) -> Vec<Rect> {
    let (dx, dy) = ((to.x - from.x).abs(), (to.y - from.y).abs());
    let (sx, sy) = ((to.x - from.x).signum(), (to.y - from.y).signum());
    let mut spans: Vec<Rect> = Vec::new();
    let mut push = |x: i32, y: i32| {
        if let Some(last) = spans.last_mut() {
            // Extend the run along the line's major axis.
            if dx >= dy && last.y == y && (last.right() == x || last.x == x + 1) {
                *last = Rect::new(last.x.min(x), y, last.width + 1, 1);
                return;
            }
            if dy > dx && last.x == x && (last.bottom() == y || last.y == y + 1) {
                *last = Rect::new(x, last.y.min(y), 1, last.height + 1);
                return;
            }
        }
        spans.push(Rect::new(x, y, 1, 1));
    };
    // The classic decision variable. When the line passes exactly halfway between two
    // pixels, GDI takes the one with the smaller coordinate (checked against `LineTo` on
    // Windows 10 in every direction).
    if dx >= dy {
        let (mut y, mut d) = (from.y, 2 * dy - dx);
        for i in 0..dx {
            push(from.x + i * sx, y);
            if d > 0 || (d == 0 && sy < 0) {
                y += sy;
                d -= 2 * dx;
            }
            d += 2 * dy;
        }
    } else {
        let (mut x, mut d) = (from.x, 2 * dx - dy);
        for i in 0..dy {
            push(x, from.y + i * sy);
            if d > 0 || (d == 0 && sx < 0) {
                x += sx;
                d -= 2 * dy;
            }
            d += 2 * dx;
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for r in line_spans(Point::new(from.0, from.1), Point::new(to.0, to.1)) {
            for y in r.y..r.bottom() {
                for x in r.x..r.right() {
                    out.push((x, y));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn lines_leave_out_their_end_point() {
        assert_eq!(pixels((0, 0), (3, 0)), [(0, 0), (1, 0), (2, 0)]);
        assert_eq!(pixels((3, 0), (0, 0)), [(1, 0), (2, 0), (3, 0)]);
        assert_eq!(pixels((0, 0), (0, 2)), [(0, 0), (0, 1)]);
        assert!(pixels((5, 5), (5, 5)).is_empty());
    }

    #[test]
    fn diagonals_step_one_pixel_at_a_time() {
        assert_eq!(pixels((0, 0), (3, 3)), [(0, 0), (1, 1), (2, 2)]);
        assert_eq!(pixels((0, 0), (4, 2)), [(0, 0), (1, 0), (2, 1), (3, 1)]);
    }

    /// Pixels GDI's `LineTo` set on Windows 10, from (0, 0).
    #[test]
    fn ties_round_like_gdi() {
        assert_eq!(pixels((0, 0), (4, 2)), [(0, 0), (1, 0), (2, 1), (3, 1)]);
        assert_eq!(
            pixels((0, 0), (-4, -2)),
            [(-3, -2), (-2, -1), (-1, -1), (0, 0)]
        );
        assert_eq!(pixels((0, 0), (4, -2)), [(0, 0), (1, -1), (2, -1), (3, -2)]);
        assert_eq!(pixels((0, 0), (-2, 4)), [(-2, 3), (-1, 1), (-1, 2), (0, 0)]);
        assert_eq!(pixels((0, 0), (2, -4)), [(0, -1), (0, 0), (1, -3), (1, -2)]);
    }

    #[test]
    fn runs_merge_into_one_rectangle() {
        assert_eq!(
            line_spans(Point::new(0, 0), Point::new(10, 0)),
            [Rect::new(0, 0, 10, 1)]
        );
        // (0,0) (1,0) | (2,1) (3,1) (4,1) | (5,2)
        assert_eq!(line_spans(Point::new(0, 0), Point::new(6, 2)).len(), 3);
    }
}
