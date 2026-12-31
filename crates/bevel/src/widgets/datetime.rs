//! The two date and time common controls: a month calendar (Win32's `SysMonthCal32`, VCL's
//! `TMonthCalendar`) and a date/time picker (`SysDateTimePick32`, `TDateTimePicker`).
//!
//! Measured on the reference VMs. XP's Date and Time Properties (`24-date-and-time`) shows
//! the classic calendar at 160×129 with no title band: an 18 px periwinkle weekday band, six
//! 18 px week rows, a 1 px #0054e3 selection box and a two-pixel gray/dark top-left edge with
//! a cream bottom-right. Vista (`13-date-and-time-change`) draws a 176×143 calendar with a
//! 25 px title band and black arrows, a 23 px weekday band with a pale rule, 15 px rows,
//! gray neighboring-month days and a light-blue dotted today box. Classic has no capture:
//! it is derived from the Windows 2000 control (blue header, red ring around today, sunken
//! field) and marked Derived in docs/themes.md.

use crate::{
    color::Color,
    date::{Date, Time, Weekday},
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent},
    menu::{Menu, MenuItem},
    paint::PaintCx,
    popup::Placement,
    scroll::{DOWN, arrow_button},
    strings::{CalendarStrings, Locale, Strings},
    text::{Font, TextStyle},
    theme::Edge,
    widget::{
        Accessible, Base, Cursor, EventCx, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::{
        CheckState,
        check::paint_embedded_check,
        spin::{Arrow, BUDDY, paint_spin_button},
    },
};

/// The sunken edge around a date picker's field, as on a combo box.
const BORDER: i32 = 2;

/// Where the pointer is in a month calendar's title band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TitleHit {
    Previous,
    Next,
    Menu,
}

/// One cell of the month grid, identified by its grid index (0 is the top-left cell).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cell {
    column: i32,
    row: i32,
}

/// A month calendar: a month grid with a title band, prev/next arrows, a month menu on the
/// title, today marking and keyboard day navigation.
pub struct MonthCalendar<M> {
    base: Base,
    /// The selected date.
    date: Date,
    /// The month the grid shows; the arrows change it without touching the selection.
    view: Date,
    /// Today, for the ring/box. Tests and examples can pin it with [`set_today`](Self::set_today).
    today: Date,
    first_day: Option<Weekday>,
    /// The app's locale (first weekday) and calendar names, synced from the `Ui`.
    locale: Locale,
    strings: CalendarStrings,
    show_title: bool,
    /// Whether Classic/XP circle today's number (Win32's `MCS_NOTODAYCIRCLE` off).
    today_circle: bool,
    focused: bool,
    /// The day cell under the pointer, for Vista's hot look.
    hover_cell: Option<Cell>,
    /// The title-band part under the pointer.
    hover_title: Option<TitleHit>,
    /// The title arrow held down.
    pressed_arrow: Option<TitleHit>,
    /// Whether the title's month menu may open (off inside a picker's drop-down popup).
    title_menu: bool,
    on_change: Option<Box<dyn Fn(Date) -> M>>,
}

impl<M> std::fmt::Debug for MonthCalendar<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MonthCalendar")
            .field("base", &self.base)
            .field("date", &self.date)
            .field("view", &self.view)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> MonthCalendar<M> {
    /// A 160×147 calendar showing today's month with its title band.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Date, MonthCalendar, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(MonthCalendar::new().with_date(Date::new(2026, 12, 14)));
    /// # }
    /// ```
    pub fn new() -> Self {
        let today = Date::today();
        Self {
            base: Base::with_size(160, 147),
            date: today,
            view: today.first_of_month(),
            today,
            first_day: None,
            locale: Locale::default(),
            strings: CalendarStrings::default(),
            show_title: true,
            today_circle: true,
            focused: false,
            hover_cell: None,
            hover_title: None,
            pressed_arrow: None,
            title_menu: true,
            on_change: None,
        }
    }

    common_widget_methods!();

    fn effective_first_day(&self) -> Weekday {
        self.first_day.unwrap_or(self.locale.first_weekday)
    }

    /// The selected date, without sending a message.
    pub fn with_date(mut self, date: Date) -> Self {
        self.set_date(date);
        self
    }

    /// Overrides the weekday the grid starts on (the locale's first weekday by default).
    pub fn first_day(mut self, first_day: Weekday) -> Self {
        self.first_day = Some(first_day);
        self
    }

    /// Shows or hides the title band (XP's Date and Time dialog hides it; a drop-down
    /// calendar shows it).
    pub fn show_caption(mut self, show_caption: bool) -> Self {
        self.show_title = show_caption;
        self
    }

    /// Hides or shows the Classic/XP red ring around today's number (Win32's
    /// `MCS_NOTODAYCIRCLE` treatment); Vista's themed today box is unaffected. On by default.
    pub fn today_circle(mut self, today_circle: bool) -> Self {
        self.today_circle = today_circle;
        self
    }

    /// Shows or hides the title band after construction, without sending a message.
    pub fn set_show_caption(&mut self, show_caption: bool) {
        self.show_title = show_caption;
    }

    /// Pins today's date, for deterministic snapshots and for apps with their own clock.
    pub fn today(mut self, today: Date) -> Self {
        self.set_today(today);
        self
    }

    /// Sends `message(date)` when the user picks or steps to another date.
    pub fn on_change(mut self, message: impl Fn(Date) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// The selected date.
    pub fn date(&self) -> Date {
        self.date
    }

    /// The month the grid displays.
    pub fn view(&self) -> Date {
        self.view
    }

    /// Sets the selected date and the shown month, without sending a message.
    pub fn set_date(&mut self, date: Date) {
        self.date = date;
        self.view = date.first_of_month();
    }

    /// Sets today's date, without sending a message.
    pub fn set_today(&mut self, today: Date) {
        self.today = today;
    }

    /// Shows a month without touching the selection, as the arrows do.
    pub fn show_month(&mut self, year: i32, month: i32) {
        self.view = Date::new(year, month, 1);
    }

    /// The calendar's internal layout for `rect`.
    fn layout(&self, rect: Rect, metrics: &crate::theme::ThemeMetrics) -> CalLayout {
        let border = metrics.calendar_inset.max(1);
        let title_height = if self.show_title {
            metrics.calendar_title_height
        } else {
            0
        };
        let header_height = metrics.calendar_header_height;
        let row_height = metrics.calendar_row_height.max(1);
        let inner_x = rect.x + border;
        let inner_width = (rect.width - 2 * border).max(7);
        let inner_y = rect.y + border;
        let title =
            (title_height > 0).then(|| Rect::new(inner_x, inner_y, inner_width, title_height));
        let header = Rect::new(inner_x, inner_y + title_height, inner_width, header_height);
        let days = Rect::new(inner_x, header.bottom(), inner_width, row_height * 6);
        let arrow = 16.min(inner_width / 3).max(8);
        let prev = Rect::new(inner_x + 2, inner_y, arrow, title_height.max(1));
        let next = Rect::new(
            inner_x + inner_width - arrow - 2,
            inner_y,
            arrow,
            title_height.max(1),
        );
        let title_text = Rect::new(
            prev.right(),
            inner_y,
            (next.x - prev.right()).max(0),
            title_height.max(1),
        );
        CalLayout {
            title,
            prev,
            next,
            title_text,
            header,
            days,
            row_height,
        }
    }

    /// The date of grid index `index`, starting from the cell holding the month's first day.
    fn date_at(&self, index: i32) -> Date {
        let first = self.view.first_of_month();
        let first_day = self.effective_first_day();
        let offset = (first.weekday().index() as i32 - first_day.index() as i32).rem_euclid(7);
        first.add_days(index as i64 - offset as i64)
    }

    /// Reports `date` as the new selection when it differs, and keeps the view on it.
    fn move_to(&mut self, date: Date, cx: &mut EventCx<'_, M>) {
        self.view = date.first_of_month();
        if date != self.date {
            self.date = date;
            if let Some(message) = &self.on_change {
                cx.emit(message(date));
            }
        }
        cx.request_redraw();
    }

    /// Shows another month from the title arrows; the selection stays put.
    fn step_month(&mut self, months: i32, cx: &mut EventCx<'_, M>) {
        self.view = self.view.add_months(months).first_of_month();
        cx.request_redraw();
    }

    /// Opens the twelve-month menu under the title.
    fn open_month_menu(&mut self, cx: &mut EventCx<'_, M>) {
        let mut menu = Menu::new();
        for month in 1..=12u32 {
            menu = menu.item(
                MenuItem::new(self.strings.month(month))
                    .command(month as u64 - 1)
                    .checked(month == self.view.month),
            );
        }
        let layout = self.layout(self.base_rect(), &cx.metrics);
        cx.popup_widget_menu(menu, layout.title_text, Placement::Below);
    }

    /// The widget's own rectangle in its coordinate space.
    fn base_rect(&self) -> Rect {
        let size = self.base.size();
        Rect::from_origin_size(Point::default(), size)
    }

    /// The title-band part under `point`, if any.
    fn title_at(&self, point: Point, layout: &CalLayout) -> Option<TitleHit> {
        layout.title?;
        if layout.prev.contains(point) {
            Some(TitleHit::Previous)
        } else if layout.next.contains(point) {
            Some(TitleHit::Next)
        } else if layout.title_text.contains(point) {
            Some(TitleHit::Menu)
        } else {
            None
        }
    }

    /// The day cell under `point`.
    fn cell_at(&self, point: Point, layout: &CalLayout) -> Option<Cell> {
        if !layout.days.contains(point) {
            return None;
        }
        let column = ((point.x - layout.days.x) * 7 / layout.days.width.max(1)).clamp(0, 6);
        let row = (point.y - layout.days.y) / layout.row_height;
        if !(0..7).contains(&column) || !(0..6).contains(&row) {
            return None;
        }
        Some(Cell { column, row })
    }

    fn cell_rect(&self, cell: Cell, layout: &CalLayout) -> Rect {
        let width = layout.days.width.max(1);
        let x = layout.days.x + cell.column * width / 7;
        let right = layout.days.x + (cell.column + 1) * width / 7;
        Rect::new(
            x,
            layout.days.y + cell.row * layout.row_height,
            (right - x).max(1),
            layout.row_height,
        )
    }

    /// The 42 day cells and their dates, for custom hit testing and layout tests. `metrics`
    /// is the active theme's layout metrics (`ThemeMetrics::default()` for Classic).
    pub fn day_cells(&self, metrics: &crate::theme::ThemeMetrics) -> Vec<(Date, Rect)> {
        let layout = self.layout(self.base_rect(), metrics);
        (0..42)
            .map(|index| {
                let cell = Cell {
                    column: index % 7,
                    row: index / 7,
                };
                (self.date_at(index), self.cell_rect(cell, &layout))
            })
            .collect()
    }

    /// Pointers for the calendar drawn at `rect` (the widget itself or a picker's popup).
    fn pointer_in(&mut self, rect: Rect, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if !self.base.enabled {
            return;
        }
        let metrics = cx.metrics;
        let layout = self.layout(rect, &metrics);
        match event.kind {
            PointerKind::Enter | PointerKind::Move => {
                let hover_title = event
                    .inside
                    .then(|| self.title_at(event.position, &layout))
                    .flatten();
                let hover_cell = event
                    .inside
                    .then(|| self.cell_at(event.position, &layout))
                    .flatten()
                    .filter(|cell| {
                        let date = self.date_at(cell.row * 7 + cell.column);
                        date.month == self.view.month
                    });
                if hover_title != self.hover_title || hover_cell != self.hover_cell {
                    self.hover_title = hover_title;
                    self.hover_cell = hover_cell;
                    cx.request_redraw();
                }
            }
            PointerKind::Leave => {
                if self.hover_title.take().is_some() || self.hover_cell.take().is_some() {
                    cx.request_redraw();
                }
            }
            PointerKind::Down => {
                if let Some(hit) = self.title_at(event.position, &layout) {
                    match hit {
                        TitleHit::Previous => {
                            self.pressed_arrow = Some(hit);
                            self.step_month(-1, cx);
                        }
                        TitleHit::Next => {
                            self.pressed_arrow = Some(hit);
                            self.step_month(1, cx);
                        }
                        TitleHit::Menu if self.title_menu => self.open_month_menu(cx),
                        TitleHit::Menu => {}
                    }
                    return;
                }
                if let Some(cell) = self.cell_at(event.position, &layout) {
                    let date = self.date_at(cell.row * 7 + cell.column);
                    let adjacent = date.month != self.view.month;
                    if adjacent && !metrics.calendar_show_adjacent {
                        return;
                    }
                    self.move_to(date, cx);
                }
            }
            PointerKind::Up => {
                if self.pressed_arrow.take().is_some() {
                    cx.request_redraw();
                }
            }
        }
    }

    /// Paints the calendar at `rect`, in the widget itself or in a picker's popup.
    fn paint_in(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let enabled = self.base.enabled;
        let layout = self.layout(rect, &metrics);
        let classic_field = !cx.nine_slice_named("MonthCalendar.Field.Normal", rect);
        if classic_field {
            cx.list()
                .fill_rect(rect, if enabled { s.window } else { s.button_face });
            cx.edge(rect, Edge::Sunken);
        }
        let mut title_color = s.highlight_text;
        if let Some(title) = layout.title {
            if cx.nine_slice_named("MonthCalendar.Title.Normal", title) {
                title_color = cx.text_color_named("MonthCalendar.Title.Normal", s.highlight_text);
            } else {
                cx.list().fill_rect(title, s.highlight);
            }
        }
        if let Some(title) = layout.title {
            let text = self
                .view
                .month_caption_with_calendar(&self.strings, metrics.calendar_title_comma);
            let style = cx.ui_style();
            let size = cx.measure(&text, style);
            let color = if enabled { title_color } else { s.gray_text };
            cx.text(
                Point::new(
                    layout.title_text.x + (layout.title_text.width - size.width).max(0) / 2,
                    title.y + (title.height - size.height).max(0) / 2,
                ),
                &text,
                color,
                style,
                None,
            );
            self.paint_arrow(cx, layout.prev, false, enabled);
            self.paint_arrow(cx, layout.next, true, enabled);
        }
        let header_classic = !cx.nine_slice_named("MonthCalendar.DayHeader.Normal", layout.header);
        if header_classic {
            cx.list().fill_rect(layout.header, s.highlight);
        }
        let header_color = cx.text_color_named("MonthCalendar.DayHeader.Normal", s.highlight_text);
        let style = cx.ui_style();
        let cell_text_height = cx.measure("0", style).height;
        let first_day = self.effective_first_day();
        for column in 0..7 {
            let weekday = Weekday::from_index(first_day.index() + column as u32);
            let text = self
                .strings
                .weekday_header(weekday, metrics.calendar_header_two_letters);
            let x = layout.days.x + column * layout.days.width / 7;
            let right = layout.days.x + (column + 1) * layout.days.width / 7;
            let cell = Rect::new(x, layout.header.y, (right - x).max(1), layout.header.height);
            let size = cx.measure(text, style);
            cx.text(
                Point::new(
                    cell.x + (cell.width - size.width).max(0) / 2,
                    cell.y + (cell.height - size.height).max(0) / 2,
                ),
                text,
                header_color,
                style,
                None,
            );
        }
        let selected_part = "MonthCalendar.Day.Selected";
        let today_part = "MonthCalendar.Day.Today";
        let hot_part = "MonthCalendar.Day.Hot";
        let selected_color = cx.text_color_named(selected_part, s.highlight_text);
        let today_color = cx.text_color_named(today_part, s.window_text);
        let hot_color = cx.text_color_named(hot_part, s.window_text);
        let day_color = cx.text_color_named("MonthCalendar.Field.Normal", s.window_text);
        for index in 0..42 {
            let cell = Cell {
                column: index % 7,
                row: index / 7,
            };
            let cell_rect = self.cell_rect(cell, &layout);
            let date = self.date_at(index);
            let adjacent = date.month != self.view.month;
            if adjacent && !metrics.calendar_show_adjacent {
                continue;
            }
            let selected = date == self.date && !adjacent;
            let today = date == self.today && !adjacent;
            let hot = self.hover_cell == Some(cell) && !selected;
            let box_rect = if metrics.calendar_today_box && (today || hot) {
                cell_rect.inset(1)
            } else {
                Rect::new(
                    cell_rect.x + (cell_rect.width - 13) / 2,
                    cell_rect.y + (cell_rect.height - 13) / 2,
                    13,
                    13,
                )
            };
            let mut color = if !enabled { s.gray_text } else { day_color };
            if adjacent {
                // Vista grays the neighboring month's days (#646464 measured in Aero Basic).
                color = s.secondary_text;
            }
            if selected {
                if !cx.nine_slice_named(selected_part, box_rect) {
                    cx.list().fill_rect(box_rect, s.highlight);
                }
                color = selected_color;
                if today && metrics.calendar_today_box {
                    self.paint_today_dots(cx, box_rect);
                }
            } else if today {
                if metrics.calendar_today_box {
                    cx.nine_slice_named(today_part, box_rect);
                    self.paint_today_dots(cx, box_rect);
                }
                color = today_color;
            } else if hot {
                if metrics.calendar_today_box {
                    cx.nine_slice_named(hot_part, box_rect);
                }
                color = hot_color;
            }
            let text = date.day.to_string();
            let size = cx.measure(&text, style);
            let origin = Point::new(
                cell_rect.x + (cell_rect.width - size.width).max(0) / 2,
                cell_rect.y + (cell_rect.height - cell_text_height).max(0) / 2,
            );
            cx.text(origin, &text, color, style, None);
            if today && !selected && !metrics.calendar_today_box && self.today_circle {
                // Classic and XP circle today with a one-pixel red ring drawn from
                // primitives. The Windows controls hide the ring while today is selected
                // (its selection box replaces the marker).
                self.paint_today_ring(cx, cell_rect, s.error_text);
            }
            if selected && self.focused && !adjacent {
                cx.focus_rect(box_rect);
            }
        }
    }

    /// Draws a title arrow from the theme, or the classic white triangle.
    fn paint_arrow(&self, cx: &mut PaintCx<'_>, rect: Rect, right: bool, enabled: bool) {
        let y = rect.y + (rect.height - 7).max(0) / 2;
        let part = if right {
            "MonthCalendar.ArrowRight.Normal"
        } else {
            "MonthCalendar.ArrowLeft.Normal"
        };
        let arrow = Rect::new(rect.x + (rect.width - 4) / 2, y, 4, 7);
        if cx.nine_slice_named(part, arrow) {
            return;
        }
        let rows: [&str; 7] = if right {
            ["##..", "###.", "####", "####", "####", "###.", "##.."]
        } else {
            ["..##", ".###", "####", "####", "####", ".###", "..##"]
        };
        let color = if enabled {
            cx.scheme.highlight_text
        } else {
            cx.scheme.gray_text
        };
        cx.list().pattern(arrow.origin(), &rows, color);
    }

    /// The Vista today box's dotted outline, drawn one pixel at a time.
    fn paint_today_dots(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let color = cx.role_color("menu_arrow").unwrap_or(cx.scheme.window_text);
        let list = cx.list();
        for x in (rect.x..rect.right()).step_by(2) {
            list.fill_rect(Rect::new(x, rect.y, 1, 1), color);
            list.fill_rect(Rect::new(x, rect.bottom() - 1, 1, 1), color);
        }
        for y in (rect.y..rect.bottom()).step_by(2) {
            list.fill_rect(Rect::new(rect.x, y, 1, 1), color);
            list.fill_rect(Rect::new(rect.right() - 1, y, 1, 1), color);
        }
    }

    /// A one-pixel ellipse around today's number (rx 6, ry 5.5), Classic/XP.
    fn paint_today_ring(&self, cx: &mut PaintCx<'_>, cell: Rect, color: Color) {
        let (cx0, cy0) = (
            cell.x as f32 + cell.width as f32 / 2.0,
            cell.y as f32 + cell.height as f32 / 2.0,
        );
        let (rx, ry) = (6.0f32, 5.5f32);
        let list = cx.list();
        let mut last: Option<(i32, i32)> = None;
        for step in 0..64 {
            let angle = step as f32 * std::f32::consts::TAU / 64.0;
            let x = (cx0 + rx * angle.cos()).round() as i32;
            let y = (cy0 + ry * angle.sin()).round() as i32;
            if last != Some((x, y)) {
                list.fill_rect(Rect::new(x, y, 1, 1), color);
                last = Some((x, y));
            }
        }
    }
}

impl<M: 'static> Default for MonthCalendar<M> {
    fn default() -> Self {
        Self::new()
    }
}

/// The rectangles a month calendar's paint and input share.
#[derive(Debug, Clone, Copy)]
struct CalLayout {
    title: Option<Rect>,
    prev: Rect,
    next: Rect,
    title_text: Rect,
    header: Rect,
    days: Rect,
    row_height: i32,
}

impl<M: 'static> WidgetImpl<M> for MonthCalendar<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn localize(&mut self, strings: &Strings, locale: &Locale) {
        if self.strings != strings.calendar {
            self.strings = strings.calendar.clone();
        }
        if self.locale != *locale {
            self.locale = locale.clone();
        }
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Calendar,
            name: String::new(),
            value: Some(self.date.short_with(&self.locale)),
            checked: None,
            description: None,
        }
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

    fn preferred_size(&self, _font: Option<&Font>, _style: TextStyle) -> Option<Size> {
        Some(Size::new(160, if self.show_title { 147 } else { 129 }))
    }

    fn preferred_size_themed(
        &self,
        _font: Option<&Font>,
        _style: TextStyle,
        metrics: &crate::theme::ThemeMetrics,
    ) -> Option<Size> {
        let title = if self.show_title {
            0
        } else {
            metrics.calendar_title_height
        };
        Some(Size::new(
            metrics.calendar_width,
            (metrics.calendar_height - title).max(1),
        ))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        self.paint_in(cx, rect);
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let rect = self.base_rect();
        self.pointer_in(rect, event, cx);
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed || !self.base.enabled {
            return false;
        }
        let command = event.modifiers.command();
        let target = match event.key {
            Key::Left => Some(self.date.add_days(-1)),
            Key::Right => Some(self.date.add_days(1)),
            Key::Up => Some(self.date.add_days(-7)),
            Key::Down => Some(self.date.add_days(7)),
            Key::PageUp if command => Some(self.date.add_years(-1)),
            Key::PageDown if command => Some(self.date.add_years(1)),
            Key::PageUp => Some(self.date.add_months(-1)),
            Key::PageDown => Some(self.date.add_months(1)),
            Key::Home => Some(self.date.first_of_month()),
            Key::End => Some(self.date.last_of_month()),
            _ => None,
        };
        match target {
            Some(date) => {
                self.move_to(date, cx);
                true
            }
            None => false,
        }
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        cx.request_redraw();
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        if command < 12 {
            self.view = Date::new(self.view.year, command as i32 + 1, 1);
            cx.request_redraw();
        }
    }
}

/// A date or time picker's style.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum DtpStyle {
    /// `M/D/YYYY` with a drop-down calendar (`DTS_SHORTDATEFORMAT`).
    #[default]
    ShortDate,
    /// `Weekday, Month D, YYYY` with a drop-down calendar (`DTS_LONGDATEFORMAT`).
    LongDate,
    /// `h:mm:ss AM/PM` with an up-down buddy (`DTS_TIMEFORMAT`).
    Time,
}

/// What a [`DateTimePicker`] reports when the user changes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateTimeValue {
    /// A date.
    Date(Date),
    /// A time of day.
    Time(Time),
    /// The `DTS_SHOWNONE` box was cleared.
    None,
}

/// The parts of a time field the keyboard can select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimePart {
    Hour,
    Minute,
    Second,
    Meridiem,
}

/// A date/time picker with both `SysDateTimePick32` styles: a combo-like date field whose
/// drop button opens a month calendar, and a time field with an up-down buddy.
pub struct DateTimePicker<M> {
    base: Base,
    style: DtpStyle,
    date: Date,
    time: Time,
    /// The `DTS_SHOWNONE` check box, and whether it is cleared.
    show_none: bool,
    checked: bool,
    focused: bool,
    /// The selected time field.
    part: TimePart,
    /// The app's locale and calendar names, synced from the `Ui`.
    locale: Locale,
    strings: CalendarStrings,
    /// Digits typed into the selected field, waiting to be committed.
    typed: String,
    /// The up-down arrow held down (time style), while the repeat timer runs.
    pressed: Option<Arrow>,
    hovered: Option<Arrow>,
    pressed_at: Point,
    /// The drop button is held down.
    drop_pushed: bool,
    hover_button: bool,
    hover_check: bool,
    /// The drop-down calendar's state.
    calendar: MonthCalendar<M>,
    open: bool,
    on_change: Option<Box<dyn Fn(DateTimeValue) -> M>>,
}

impl<M> std::fmt::Debug for DateTimePicker<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DateTimePicker")
            .field("base", &self.base)
            .field("style", &self.style)
            .field("date", &self.date)
            .field("time", &self.time)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> DateTimePicker<M> {
    /// A 145×21 picker in `style`, set to today at midnight.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{DateTimePicker, DtpStyle, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(DateTimePicker::new(DtpStyle::ShortDate));
    /// # }
    /// ```
    pub fn new(style: DtpStyle) -> Self {
        let today = Date::today();
        let mut calendar = MonthCalendar::new().today(today);
        calendar.title_menu = false;
        Self {
            base: Base::with_size(145, 21),
            style,
            date: today,
            time: Time::default(),
            show_none: false,
            checked: true,
            focused: false,
            part: TimePart::Hour,
            locale: Locale::default(),
            strings: CalendarStrings::default(),
            typed: String::new(),
            pressed: None,
            hovered: None,
            pressed_at: Point::default(),
            drop_pushed: false,
            hover_button: false,
            hover_check: false,
            calendar,
            open: false,
            on_change: None,
        }
    }

    common_widget_methods!();

    /// The starting date, or none for a cleared `DTS_SHOWNONE` box. Silent.
    pub fn with_date(mut self, date: Option<Date>) -> Self {
        self.set_date(date);
        self
    }

    /// The starting time, or none for a cleared `DTS_SHOWNONE` box. Silent.
    pub fn with_time(mut self, time: Option<Time>) -> Self {
        self.set_time(time);
        self
    }

    /// Pins the drop-down calendar's today marker, for deterministic snapshots.
    pub fn today(mut self, today: Date) -> Self {
        self.set_today(today);
        self
    }

    /// Sets the today marker silently.
    pub fn set_today(&mut self, today: Date) {
        self.calendar.set_today(today);
    }

    /// Adds the `DTS_SHOWNONE` check box.
    pub fn show_none(mut self, show_none: bool) -> Self {
        self.show_none = show_none;
        self
    }

    /// Sends a message when the user edits the date, the time or the check box.
    pub fn on_change(mut self, message: impl Fn(DateTimeValue) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// The shown date, or `None` when the check box is cleared or the style is `Time`.
    pub fn date(&self) -> Option<Date> {
        if self.style == DtpStyle::Time || !self.checked {
            None
        } else {
            Some(self.date)
        }
    }

    /// The shown time, or `None` when the check box is cleared or the style is a date.
    pub fn time(&self) -> Option<Time> {
        if self.style != DtpStyle::Time || !self.checked {
            None
        } else {
            Some(self.time)
        }
    }

    /// Sets the date silently and checks a `DTS_SHOWNONE` box. An open drop-down keeps
    /// its calendar highlight.
    pub fn set_date(&mut self, date: Option<Date>) {
        match date {
            Some(date) => {
                self.date = date;
                self.checked = true;
            }
            None => self.checked = false,
        }
        if !self.open {
            self.calendar.set_date(self.date);
        }
    }

    /// Sets the time silently and checks a `DTS_SHOWNONE` box.
    pub fn set_time(&mut self, time: Option<Time>) {
        match time {
            Some(time) => {
                self.time = time;
                self.checked = true;
            }
            None => self.checked = false,
        }
        self.typed.clear();
    }

    /// The field's date or time style.
    pub fn style(&self) -> DtpStyle {
        self.style
    }

    /// Whether the drop-down calendar is open.
    pub fn is_dropped_down(&self) -> bool {
        self.open
    }

    fn is_date_style(&self) -> bool {
        self.style != DtpStyle::Time
    }

    fn field_rect(&self, metrics: &crate::theme::ThemeMetrics) -> Rect {
        let size = self.base.size();
        let reserved = if self.is_date_style() {
            metrics.combo_button_width
        } else {
            BUDDY
        };
        Rect::new(0, 0, (size.width - reserved).max(1), size.height)
    }

    fn button_rect(&self, metrics: &crate::theme::ThemeMetrics) -> Rect {
        let size = self.base.size();
        Rect::new(
            size.width - BORDER - metrics.combo_button_width,
            BORDER,
            metrics.combo_button_width,
            (size.height - 2 * BORDER).max(1),
        )
    }

    fn arrows(&self) -> (Rect, Rect) {
        let size = self.base.size();
        let buddy = Rect::new(size.width - BUDDY, 0, BUDDY, (size.height - 1).max(1));
        let top = buddy.height / 2;
        (
            Rect::new(buddy.x, buddy.y, buddy.width, top),
            Rect::new(buddy.x, buddy.y + top, buddy.width, buddy.height - top),
        )
    }

    fn arrow_at(&self, point: Point) -> Option<Arrow> {
        let (up, down) = self.arrows();
        if up.contains(point) {
            Some(Arrow::Up)
        } else if down.contains(point) {
            Some(Arrow::Down)
        } else {
            None
        }
    }

    /// The `DTS_SHOWNONE` check box's rectangle.
    fn check_rect(&self) -> Rect {
        let size = self.base.size();
        Rect::new(3, (size.height - 13) / 2, 13, 13)
    }

    /// The text origin of the date/time text.
    fn text_left(&self) -> i32 {
        if self.show_none { 19 } else { 3 }
    }

    /// The text shown in the closed field.
    fn text(&self) -> String {
        if !self.checked {
            return String::new();
        }
        match self.style {
            DtpStyle::ShortDate => self.date.short_with(&self.locale),
            DtpStyle::LongDate => self.date.long_with_calendar(&self.strings),
            DtpStyle::Time => self.time.format_with_calendar(&self.strings, &self.locale),
        }
    }

    fn hour_text(&self) -> String {
        if self.locale.hour_24 {
            format!("{:02}", self.time.hour)
        } else {
            self.time.hour12().to_string()
        }
    }

    fn meridiem_text(&self) -> &str {
        if self.time.hour < 12 {
            &self.strings.am
        } else {
            &self.strings.pm
        }
    }

    fn part_next(&self, part: TimePart) -> TimePart {
        match part {
            TimePart::Hour => TimePart::Minute,
            TimePart::Minute => TimePart::Second,
            TimePart::Second => {
                if self.locale.hour_24 {
                    TimePart::Hour
                } else {
                    TimePart::Meridiem
                }
            }
            TimePart::Meridiem => TimePart::Hour,
        }
    }

    fn part_previous(&self, part: TimePart) -> TimePart {
        match part {
            TimePart::Hour => {
                if self.locale.hour_24 {
                    TimePart::Second
                } else {
                    TimePart::Meridiem
                }
            }
            TimePart::Minute => TimePart::Hour,
            TimePart::Second => TimePart::Minute,
            TimePart::Meridiem => TimePart::Second,
        }
    }

    fn report(&mut self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_change {
            let value = if !self.checked {
                DateTimeValue::None
            } else if self.is_date_style() {
                DateTimeValue::Date(self.date)
            } else {
                DateTimeValue::Time(self.time)
            };
            cx.emit(message(value));
        }
        cx.request_redraw();
    }

    fn drop_down(&mut self, cx: &mut EventCx<'_, M>) {
        if self.open || !self.base.enabled || !self.is_date_style() {
            return;
        }
        let metrics = cx.metrics;
        let size = Size::new(metrics.calendar_width, metrics.calendar_height);
        self.calendar.set_date(self.date);
        self.open = true;
        let anchor = Rect::from_origin_size(Point::default(), self.base.size());
        cx.open_popup(anchor, size);
        cx.request_redraw();
    }

    fn close_up(&mut self, commit: bool, cx: &mut EventCx<'_, M>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.drop_pushed = false;
        cx.close_popup();
        if commit {
            let date = self.calendar.date;
            let changed = date != self.date;
            self.date = date;
            self.checked = true;
            if changed {
                self.report(cx);
            }
        } else {
            // Esc restores the committed date, including one the app changed while open.
            self.calendar.set_date(self.date);
        }
        cx.request_redraw();
    }

    /// Steps the selected time field by `delta`, wrapping, and reports it.
    fn step_time(&mut self, delta: i32, cx: &mut EventCx<'_, M>) {
        if !self.checked {
            self.checked = true;
            self.report(cx);
        }
        let mut time = self.time;
        match self.part {
            TimePart::Hour => time.hour = (time.hour as i32 + delta).rem_euclid(24) as u32,
            TimePart::Minute => time.minute = (time.minute as i32 + delta).rem_euclid(60) as u32,
            TimePart::Second => time.second = (time.second as i32 + delta).rem_euclid(60) as u32,
            TimePart::Meridiem => {
                time.hour =
                    (time.hour as i32 + if delta >= 0 { 12 } else { -12 }).rem_euclid(24) as u32;
            }
        }
        self.time = time;
        self.typed.clear();
        self.report(cx);
    }

    /// Types a digit into the selected time field and advances after a full value.
    fn type_digit(&mut self, digit: u32, cx: &mut EventCx<'_, M>) {
        if !self.checked {
            self.checked = true;
        }
        let (max, after) = match self.part {
            TimePart::Hour => (
                if self.locale.hour_24 { 23 } else { 12 },
                self.part_next(TimePart::Hour),
            ),
            TimePart::Minute | TimePart::Second => (59, self.part_next(self.part)),
            TimePart::Meridiem => return,
        };
        self.typed.push(char::from_digit(digit, 10).unwrap_or('0'));
        let value: u32 = self.typed.parse().unwrap_or(0);
        let value = value.min(max);
        match self.part {
            TimePart::Hour if self.locale.hour_24 => self.time.hour = value,
            TimePart::Hour => {
                let hour12 = if value == 0 { 12 } else { value };
                let afternoon = self.time.hour >= 12;
                self.time.hour = if afternoon {
                    hour12 % 12 + 12
                } else {
                    hour12 % 12
                };
                if hour12 == 12 {
                    self.time.hour = if afternoon { 12 } else { 0 };
                }
            }
            TimePart::Minute => self.time.minute = value,
            TimePart::Second => self.time.second = value,
            TimePart::Meridiem => {}
        }
        let complete = self.typed.len() >= 2 || value * 10 > max;
        if complete {
            self.typed.clear();
            self.part = after;
        }
        self.report(cx);
    }

    /// The time field's selectable segments and their rectangles, measured with `measure`.
    fn time_segments(&self, measure: impl Fn(&str) -> Size) -> Vec<(TimePart, Rect)> {
        let metrics = crate::theme::ThemeMetrics::default();
        let field = self.field_rect(&metrics);
        let height = measure("0").height;
        let y = field.y + field.height / 2 - height / 2;
        let mut x = field.x + self.text_left();
        let mut out = Vec::with_capacity(4);
        let mut pieces = vec![
            (TimePart::Hour, self.hour_text()),
            (TimePart::Minute, format!("{:02}", self.time.minute)),
            (TimePart::Second, format!("{:02}", self.time.second)),
        ];
        if !self.locale.hour_24 {
            pieces.push((TimePart::Meridiem, self.meridiem_text().to_owned()));
        }
        for (part, text) in pieces {
            let width = measure(&text).width;
            out.push((part, Rect::new(x, y, width.max(1), height)));
            x += width;
            x += if part == TimePart::Hour || part == TimePart::Minute {
                measure(":").width
            } else {
                measure(" ").width
            };
        }
        out
    }
}

impl<M: 'static> WidgetImpl<M> for DateTimePicker<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn localize(&mut self, strings: &Strings, locale: &Locale) {
        if self.strings != strings.calendar {
            self.strings = strings.calendar.clone();
        }
        if self.locale != *locale {
            self.locale = locale.clone();
            if self.locale.hour_24 && self.part == TimePart::Meridiem {
                self.part = TimePart::Hour;
            }
        }
        self.calendar.localize(strings, locale);
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::DateTimePicker,
            name: String::new(),
            value: Some(self.text()),
            checked: self.show_none.then_some(if self.checked {
                CheckState::Checked
            } else {
                CheckState::Unchecked
            }),
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            keys_first: false,
            arrows: true,
            chars: true,
            all_keys: self.open,
            enter: false,
            tabs: false,
        }
    }

    fn has_caret(&self) -> bool {
        false
    }

    fn cursor(&self, point: Point) -> Cursor {
        let metrics = crate::theme::ThemeMetrics::default();
        let on_button = if self.is_date_style() {
            self.button_rect(&metrics).contains(point)
        } else {
            self.arrow_at(point).is_some()
        };
        if on_button {
            Cursor::Arrow
        } else {
            Cursor::Text
        }
    }

    fn preferred_size(&self, _font: Option<&Font>, _style: TextStyle) -> Option<Size> {
        Some(Size::new(self.base.size().width, 21))
    }

    fn preferred_size_themed(
        &self,
        _font: Option<&Font>,
        _style: TextStyle,
        metrics: &crate::theme::ThemeMetrics,
    ) -> Option<Size> {
        let height = if metrics.edit_height > 0 {
            metrics.edit_height
        } else if metrics.combo_height > 0 {
            metrics.combo_height
        } else {
            21
        };
        Some(Size::new(self.base.size().width, height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let rect = cx.rect;
        let enabled = self.base.enabled;
        let field_name = if !enabled {
            if self.is_date_style() {
                "ComboBox.Field.Disabled"
            } else {
                "Edit.Field.Disabled"
            }
        } else if self.is_date_style() {
            "ComboBox.Field.Normal"
        } else {
            "Edit.Field.Normal"
        };
        let themed = cx.nine_slice_named(field_name, rect);
        if !themed {
            cx.list()
                .fill_rect(rect, if enabled { s.window } else { s.button_face });
            cx.edge(rect, Edge::Sunken);
        }
        let field = self.field_rect(&metrics).translate(rect.origin());
        if self.show_none {
            let state = if self.checked {
                CheckState::Checked
            } else {
                CheckState::Unchecked
            };
            paint_embedded_check(
                cx,
                self.check_rect().translate(rect.origin()),
                state,
                self.hover_check,
                enabled,
            );
        }
        let text_color = cx.text_color_named(field_name, s.window_text);
        let text_color = if enabled { text_color } else { s.gray_text };
        let style = cx.ui_style();
        let x = field.x + self.text_left();
        let y = field.y + (field.height - cx.measure("0", style).height).max(0) / 2;
        if self.is_date_style() {
            let text = self.text();
            let inner = if themed { field } else { field.inset(BORDER) };
            cx.list().push_clip(inner);
            cx.text(Point::new(x, y), &text, text_color, style, None);
            cx.list().pop_clip();
        } else {
            let style = cx.ui_style();
            let segments = self.time_segments(|text| cx.measure(text, style));
            for &(part, segment) in &segments {
                let segment = segment.translate(rect.origin());
                let text = match part {
                    TimePart::Hour => self.hour_text(),
                    TimePart::Minute => format!("{:02}", self.time.minute),
                    TimePart::Second => format!("{:02}", self.time.second),
                    TimePart::Meridiem => self.meridiem_text().to_owned(),
                };
                let selected = self.focused && self.checked && part == self.part;
                if selected {
                    cx.list().fill_rect(segment.inset(-1), s.highlight);
                }
                let color = if selected {
                    s.highlight_text
                } else {
                    text_color
                };
                cx.text(Point::new(segment.x, segment.y), &text, color, style, None);
            }
            // The separators are part of the time text: `:` between hour, minute and
            // second, and the space before AM/PM (which only reserves width). Draw them
            // after the segment fills so a selected field's highlight never covers a colon.
            for &(part, segment) in &segments {
                if matches!(part, TimePart::Hour | TimePart::Minute) {
                    let segment = segment.translate(rect.origin());
                    cx.text(
                        Point::new(segment.right(), segment.y),
                        ":",
                        text_color,
                        style,
                        None,
                    );
                }
            }
        }
        if !self.is_date_style() {
            let (up, down) = self.arrows();
            for (arrow, box_rect) in [(Arrow::Up, up), (Arrow::Down, down)] {
                let pressed = self.pressed == Some(arrow);
                let hot = self.hovered == Some(arrow);
                let state = if !enabled {
                    "Disabled"
                } else if pressed {
                    "Pressed"
                } else if hot {
                    "Hot"
                } else {
                    "Normal"
                };
                let name = match (arrow, state) {
                    (Arrow::Up, "Disabled") => "Spin.Up.Disabled",
                    (Arrow::Up, "Pressed") => "Spin.Up.Pressed",
                    (Arrow::Up, "Hot") => "Spin.Up.Hot",
                    (Arrow::Up, _) => "Spin.Up.Normal",
                    (Arrow::Down, "Disabled") => "Spin.Down.Disabled",
                    (Arrow::Down, "Pressed") => "Spin.Down.Pressed",
                    (Arrow::Down, "Hot") => "Spin.Down.Hot",
                    (Arrow::Down, _) => "Spin.Down.Normal",
                };
                let box_rect = box_rect.translate(rect.origin());
                if !cx.nine_slice_named(name, box_rect) {
                    paint_spin_button(cx, box_rect, arrow, pressed, enabled);
                }
            }
        } else {
            let button = self.button_rect(&metrics).translate(rect.origin());
            let (name, arrow) = if !enabled {
                ("ComboBox.DropButton.Disabled", "ComboBox.Arrow.Disabled")
            } else if self.drop_pushed {
                ("ComboBox.DropButton.Pressed", "ComboBox.Arrow.Pressed")
            } else if self.open {
                if cx.part_named("ComboBox.DropButton.Open").is_some() {
                    ("ComboBox.DropButton.Open", "ComboBox.Arrow.Normal")
                } else {
                    ("ComboBox.DropButton.Normal", "ComboBox.Arrow.Normal")
                }
            } else if self.hover_button {
                ("ComboBox.DropButton.Hot", "ComboBox.Arrow.Hot")
            } else {
                ("ComboBox.DropButton.Normal", "ComboBox.Arrow.Normal")
            };
            if cx.nine_slice_named(name, button) {
                cx.nine_slice_named(arrow, button);
            } else {
                arrow_button(cx, button, &DOWN, self.drop_pushed, enabled);
            }
        }
        if self.focused && !self.show_none {
            cx.focus_rect(rect.inset(1));
        }
    }

    fn paint_popup(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        self.calendar.paint_in(cx, rect);
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if !self.base.enabled {
            return;
        }
        let metrics = cx.metrics;
        let button = self.button_rect(&metrics);
        let field = self.field_rect(&metrics);
        let check = self.check_rect();
        let (hover_button, hover_check) = if event.inside {
            (
                self.is_date_style() && button.contains(event.position),
                self.show_none && check.contains(event.position),
            )
        } else {
            (false, false)
        };
        if hover_button != self.hover_button || hover_check != self.hover_check {
            self.hover_button = hover_button;
            self.hover_check = hover_check;
            cx.request_redraw();
        }
        if self.is_date_style() {
            if event.kind == PointerKind::Down && self.show_none && check.contains(event.position) {
                self.checked = !self.checked;
                self.report(cx);
                return;
            }
            if event.kind == PointerKind::Down && button.contains(event.position) {
                self.drop_pushed = true;
                self.drop_down(cx);
                return;
            }
            if event.kind == PointerKind::Up && self.drop_pushed {
                self.drop_pushed = false;
                cx.request_redraw();
            }
            return;
        }
        let arrow = event
            .inside
            .then(|| self.arrow_at(event.position))
            .flatten();
        if arrow != self.hovered {
            self.hovered = arrow;
            cx.request_redraw();
        }
        match event.kind {
            PointerKind::Down => {
                if self.show_none && check.contains(event.position) {
                    self.checked = !self.checked;
                    self.report(cx);
                    return;
                }
                if let Some(arrow) = arrow {
                    self.pressed = Some(arrow);
                    self.pressed_at = event.position;
                    self.step_time(if arrow == Arrow::Up { 1 } else { -1 }, cx);
                    cx.set_timer(std::time::Duration::from_millis(200));
                    cx.request_redraw();
                    return;
                }
                let field = field.inset(if self.show_none { BORDER } else { 0 });
                if field.contains(event.position) {
                    let font = cx.font();
                    let style = cx.style;
                    let segments =
                        self.time_segments(|text| crate::text::measure(font, text, style));
                    if let Some((part, _)) = segments
                        .into_iter()
                        .find(|(_, rect)| rect.contains(event.position))
                    {
                        self.part = part;
                        self.typed.clear();
                        cx.request_redraw();
                    }
                }
            }
            PointerKind::Move => {
                if self.pressed.is_some() {
                    self.pressed_at = event.position;
                }
            }
            PointerKind::Up => {
                if self.pressed.take().is_some() {
                    cx.stop_timer();
                    cx.request_redraw();
                }
            }
            PointerKind::Enter | PointerKind::Leave => {}
        }
    }

    fn popup_pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let size = Size::new(metrics.calendar_width, metrics.calendar_height);
        let rect = Rect::from_origin_size(Point::default(), size);
        self.calendar.pointer_in(rect, event, cx);
        let changed = self.calendar.date != self.date;
        cx.redraw_popup();
        let on_day = event.kind == PointerKind::Up
            && self
                .calendar
                .layout(rect, &metrics)
                .days
                .contains(event.position);
        if on_day || (event.kind == PointerKind::Up && changed) {
            self.close_up(true, cx);
        }
    }

    fn popup_closed(&mut self, cx: &mut EventCx<'_, M>) {
        if self.open {
            self.open = false;
            self.drop_pushed = false;
            self.calendar.set_date(self.date);
            cx.request_redraw();
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let Some(arrow) = self.pressed else {
            return;
        };
        cx.set_timer(std::time::Duration::from_millis(50));
        if self.arrow_at(self.pressed_at) == Some(arrow) {
            self.step_time(if arrow == Arrow::Up { 1 } else { -1 }, cx);
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed || !self.base.enabled {
            return false;
        }
        if self.is_date_style() {
            let modifiers = event.modifiers;
            if (event.key == Key::F(4) && !modifiers.alt)
                || (modifiers.alt && matches!(event.key, Key::Down | Key::Up))
            {
                if self.open {
                    self.close_up(true, cx);
                } else {
                    self.drop_down(cx);
                }
                return true;
            }
            if self.open {
                match event.key {
                    Key::Enter => {
                        self.close_up(true, cx);
                        return true;
                    }
                    Key::Escape => {
                        self.close_up(false, cx);
                        return true;
                    }
                    _ => {}
                }
                let handled = self.calendar.key(event, cx);
                if handled {
                    cx.redraw_popup();
                    cx.request_redraw();
                }
                return handled;
            }
            if self.show_none && event.key == Key::Space {
                self.checked = !self.checked;
                self.report(cx);
                return true;
            }
            return false;
        }
        match event.key {
            Key::Left => {
                self.part = self.part_previous(self.part);
                self.typed.clear();
                cx.request_redraw();
                true
            }
            Key::Right => {
                self.part = self.part_next(self.part);
                self.typed.clear();
                cx.request_redraw();
                true
            }
            Key::Up => {
                self.step_time(1, cx);
                true
            }
            Key::Down => {
                self.step_time(-1, cx);
                true
            }
            Key::Home => {
                let value = 0;
                self.apply_time_value(value, cx);
                true
            }
            Key::End => {
                let value = match self.part {
                    TimePart::Hour => {
                        if self.locale.hour_24 {
                            23
                        } else {
                            12
                        }
                    }
                    TimePart::Minute | TimePart::Second => 59,
                    TimePart::Meridiem => return true,
                };
                self.apply_time_value(value, cx);
                true
            }
            _ => false,
        }
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.is_date_style() || !self.base.enabled {
            return;
        }
        for ch in text.chars() {
            if let Some(digit) = ch.to_digit(10) {
                if self.part == TimePart::Meridiem {
                    continue;
                }
                self.type_digit(digit, cx);
            } else if !self.locale.hour_24 && matches!(ch, 'a' | 'A' | 'p' | 'P') {
                let pm = matches!(ch, 'p' | 'P');
                self.part = TimePart::Meridiem;
                let hour12 = self.time.hour12();
                self.time.hour = if pm { hour12 % 12 + 12 } else { hour12 % 12 };
                if hour12 == 12 {
                    self.time.hour = if pm { 12 } else { 0 };
                }
                self.checked = true;
                self.report(cx);
            }
        }
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        if !focused {
            self.typed.clear();
        } else if self.is_date_style() {
            self.close_up(true, cx);
        }
        cx.request_redraw();
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        self.calendar.menu_command(command, cx);
    }
}

impl<M: 'static> DateTimePicker<M> {
    /// Applies a typed value to the selected time field (Home/End).
    fn apply_time_value(&mut self, value: u32, cx: &mut EventCx<'_, M>) {
        match self.part {
            TimePart::Hour if self.locale.hour_24 => self.time.hour = value.min(23),
            TimePart::Hour => {
                let hour12 = if value == 0 { 12 } else { value };
                let afternoon = self.time.hour >= 12;
                self.time.hour = if afternoon {
                    hour12 % 12 + 12
                } else {
                    hour12 % 12
                };
                if hour12 == 12 {
                    self.time.hour = if afternoon { 12 } else { 0 };
                }
            }
            TimePart::Minute => self.time.minute = value.min(59),
            TimePart::Second => self.time.second = value.min(59),
            TimePart::Meridiem => {}
        }
        self.checked = true;
        self.report(cx);
    }
}

impl<M: 'static> Widget<M> for MonthCalendar<M> {}
impl<M: 'static> Widget<M> for DateTimePicker<M> {}
