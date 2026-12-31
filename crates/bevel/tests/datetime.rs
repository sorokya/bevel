//! The month calendar and date/time picker: date arithmetic through the widgets, keyboard
//! and mouse editing, silent setters, accessibility and Classic/XP/Vista snapshots.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Date, DateTimePicker, DateTimeValue, DtpStyle, Font, Handle, Key, Modifiers,
    MonthCalendar, Point, Rect, Theme, Time, Ui, Weekday,
    testing::{Harness, command_modifiers},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

/// The capture date, and the day the reference VMs show as today.
fn today() -> Date {
    Date::new(2026, 12, 12)
}

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Date(Date),
    Value(DateTimeValue),
}

struct DateTimeApp {
    calendar: Handle<MonthCalendar<Msg>>,
    short: Handle<DateTimePicker<Msg>>,
    time: Handle<DateTimePicker<Msg>>,
    none: Handle<DateTimePicker<Msg>>,
    log: Vec<Msg>,
}

impl Application for DateTimeApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Date and time")
            .position(4, 4)
            .size(412, 248);
        let calendar = form.add(
            MonthCalendar::new()
                .date(today())
                .today(today())
                .bounds(8, 8, 160, 147)
                .on_change(Msg::Date),
        );
        let short = form.add(
            DateTimePicker::new(DtpStyle::ShortDate)
                .date(Some(today()))
                .today(today())
                .bounds(180, 8, 145, 21)
                .on_change(Msg::Value),
        );
        let time = form.add(
            DateTimePicker::new(DtpStyle::Time)
                .time(Some(Time::new(10, 4, 1)))
                .today(today())
                .bounds(180, 38, 145, 21)
                .on_change(Msg::Value),
        );
        form.add(
            DateTimePicker::new(DtpStyle::LongDate)
                .date(Some(today()))
                .today(today())
                .bounds(8, 166, 206, 21)
                .on_change(Msg::Value),
        );
        let none = form.add(
            DateTimePicker::new(DtpStyle::ShortDate)
                .date(Some(today()))
                .today(today())
                .show_none(true)
                .bounds(8, 196, 160, 21)
                .on_change(Msg::Value),
        );
        DateTimeApp {
            calendar,
            short,
            time,
            none,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<DateTimeApp> {
    Harness::new(432, 280).expect("a GPU adapter")
}

fn rect<W: bevel::Widget<Msg>>(h: &Harness<DateTimeApp>, widget: Handle<W>) -> Rect {
    h.widget_rect(widget).expect("shown")
}

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
fn register_fonts(ui: &mut Ui<Msg>) {
    ui.set_theme_font(
        "bevel XP Sans",
        Font::from_bytes(XP_FONT).expect("the XP strike"),
    );
    ui.set_theme_font(
        "bevel Caption Sans",
        Font::from_bytes(CAPTION_FONT).expect("the caption strike"),
    );
    ui.set_theme_font(
        "bevel UI Sans",
        Font::from_bytes(VISTA_FONT).expect("the Vista strike"),
    );
    ui.set_theme_font(
        "bevel Vista UI Sans",
        Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike"),
    );
}

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
fn with_theme(h: &mut Harness<DateTimeApp>, theme: Theme) {
    register_fonts(h.ui());
    h.ui().set_theme(theme);
}

#[test]
fn calendar_arithmetic_matches_the_widget() {
    // The value type's own unit tests cover the raw arithmetic; here the widget's grid
    // agrees about the weekday and the month lengths it draws.
    let mut h = harness();
    let calendar = h.app().calendar;
    h.ui()[calendar].set_date(Date::new(2002, 1, 1));
    assert_eq!(h.ui()[calendar].get_date().weekday(), Weekday::Tuesday);
    h.ui()[calendar].set_date(Date::new(2002, 1, 31));
    assert_eq!(
        h.ui()[calendar].get_date().last_of_month(),
        Date::new(2002, 1, 31)
    );
    assert_eq!(
        h.ui()[calendar].get_date().add_months(1),
        Date::new(2002, 2, 28)
    );
}

#[test]
fn keyboard_moves_the_day_and_the_month() {
    let mut h = harness();
    let calendar = h.app().calendar;
    h.focus_widget(calendar);
    h.ui()[calendar].set_date(Date::new(2002, 1, 1));
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.ui()[calendar].get_date(), Date::new(2002, 1, 2));
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[calendar].get_date(), Date::new(2002, 1, 9));
    h.press_key(Key::PageDown, Modifiers::NONE);
    assert_eq!(h.ui()[calendar].get_date(), Date::new(2002, 2, 9));
    h.press_key(Key::PageDown, command_modifiers());
    assert_eq!(h.ui()[calendar].get_date(), Date::new(2003, 2, 9));
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(h.ui()[calendar].get_date(), Date::new(2003, 2, 1));
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[calendar].get_date(), Date::new(2003, 2, 28));
    assert_eq!(h.app().log.last(), Some(&Msg::Date(Date::new(2003, 2, 28))));
}

#[test]
fn clicking_a_day_selects_it() {
    let mut h = harness();
    let calendar = h.app().calendar;
    let r = rect(&h, calendar);
    // December 2026 starts on Tuesday; 15 December is row 2, column 2 (Sunday first).
    let x = r.x + 1 + 2 * 22 + 11;
    let y = r.y + 1 + 18 + 18 + 2 * 18 + 9;
    h.click(Point::new(x, y));
    assert_eq!(h.ui()[calendar].get_date(), Date::new(2026, 12, 15));
    assert_eq!(h.app().log, [Msg::Date(Date::new(2026, 12, 15))]);
}

#[cfg(feature = "theme-vista")]
#[test]
fn clicking_a_trailing_day_moves_to_it() {
    let mut h = harness();
    let calendar = h.app().calendar;
    h.ui()[calendar].set_date(Date::new(2026, 11, 30));
    with_theme(&mut h, Theme::vista().expect("Vista"));
    let r = rect(&h, calendar);
    // November 2026 starts on Sunday; its last row shows 29, 30 and 1..5 December.
    // The 3 December cell is row 4, column 4 (Sunday-first).
    let x = r.x + 1 + 4 * 22 + 11;
    let y = r.y + 1 + 25 + 23 + 4 * 15 + 7;
    h.click(Point::new(x, y));
    assert_eq!(h.ui()[calendar].get_date(), Date::new(2026, 12, 3));
    assert_eq!(
        h.ui()[calendar].view(),
        Date::new(2026, 12, 1),
        "the grid follows the clicked day"
    );
}

#[test]
fn the_drop_down_picks_a_date() {
    let mut h = harness();
    let short = h.app().short;
    let r = rect(&h, short);
    // The drop button is the right 16 px of the 21 px field.
    h.click(Point::new(r.right() - 9, r.y + 10));
    assert!(h.ui()[short].is_dropped_down());
    h.assert_snapshot("datetime_drop_down");
    // The popup opens right below the field: title 18, header 18, then 18 px rows.
    // Click 15 December (row 2, column 2 of a Sunday-first December 2026).
    h.click(Point::new(
        r.x + 1 + 2 * 22 + 11,
        r.bottom() + 1 + 18 + 18 + 2 * 18 + 9,
    ));
    assert!(!h.ui()[short].is_dropped_down());
    assert_eq!(h.ui()[short].get_date(), Some(Date::new(2026, 12, 15)));
    assert_eq!(
        h.app().log,
        [Msg::Value(DateTimeValue::Date(Date::new(2026, 12, 15)))]
    );
}

#[test]
fn the_drop_down_closes_without_changing_on_escape() {
    let mut h = harness();
    let short = h.app().short;
    h.focus_widget(short);
    h.press_key(Key::F(4), Modifiers::NONE);
    assert!(h.ui()[short].is_dropped_down());
    h.press_key(Key::Left, Modifiers::NONE);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[short].is_dropped_down());
    assert_eq!(h.ui()[short].get_date(), Some(today()));
    assert!(h.app().log.is_empty());
}

#[test]
fn app_date_change_while_open_survives_escape() {
    let mut h = harness();
    let short = h.app().short;
    h.focus_widget(short);
    h.press_key(Key::F(4), Modifiers::NONE);
    assert!(h.ui()[short].is_dropped_down());
    // Moving the calendar highlight does not commit the value before the picker closes.
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.ui()[short].get_date(), Some(today()));
    // The app changes the committed date while the calendar is open; it must not move
    // the highlight, and Esc leaves the app's value in place.
    let app_date = Date::new(2026, 12, 20);
    h.ui()[short].set_date(Some(app_date));
    assert_eq!(h.ui()[short].get_date(), Some(app_date));
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[short].is_dropped_down());
    assert_eq!(h.ui()[short].get_date(), Some(app_date));
    assert!(h.app().log.is_empty());
}

#[test]
fn time_fields_edit_with_the_keyboard() {
    let mut h = harness();
    let time = h.app().time;
    h.focus_widget(time);
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[time].get_time(), Some(Time::new(11, 4, 1)));
    h.press_key(Key::Right, Modifiers::NONE);
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[time].get_time(), Some(Time::new(11, 5, 1)));
    // Typing replaces the selected field and advances after two digits.
    h.type_text("30");
    assert_eq!(h.ui()[time].get_time(), Some(Time::new(11, 30, 1)));
    // "p" selects PM without touching the minutes.
    h.type_text("p");
    assert_eq!(h.ui()[time].get_time(), Some(Time::new(23, 30, 1)));
    assert_eq!(h.app().log.len(), 5);
}

#[test]
fn setters_are_silent() {
    let mut h = harness();
    let calendar = h.app().calendar;
    let short = h.app().short;
    let time = h.app().time;
    let none = h.app().none;
    h.ui()[calendar].set_date(Date::new(2000, 1, 1));
    h.ui()[calendar].show_month(1999, 6);
    h.ui()[short].set_date(Some(Date::new(2001, 2, 3)));
    h.ui()[time].set_time(Some(Time::new(1, 2, 3)));
    h.ui()[none].set_date(None);
    assert!(h.app().log.is_empty());
    assert_eq!(h.ui()[short].get_date(), Some(Date::new(2001, 2, 3)));
    assert_eq!(h.ui()[time].get_time(), Some(Time::new(1, 2, 3)));
    assert_eq!(h.ui()[none].get_date(), None);
}

#[test]
fn accessibility_reports_roles_and_values() {
    let mut h = harness();
    let calendar = h.app().calendar;
    let short = h.app().short;
    let time = h.app().time;
    let none = h.app().none;
    let info = h.accessible(calendar).expect("calendar info");
    assert_eq!(info.role, bevel::Role::Calendar);
    assert_eq!(info.value.as_deref(), Some("12/12/2026"));
    let info = h.accessible(short).expect("picker info");
    assert_eq!(info.role, bevel::Role::DateTimePicker);
    assert_eq!(info.value.as_deref(), Some("12/12/2026"));
    assert_eq!(info.checked, None);
    let info = h.accessible(time).expect("time info");
    assert_eq!(info.value.as_deref(), Some("10:04:01 AM"));
    let info = h.accessible(none).expect("none info");
    assert_eq!(info.checked, Some(bevel::CheckState::Checked));
    h.ui()[none].set_date(None);
    let info = h.accessible(none).expect("none info");
    assert_eq!(info.checked, Some(bevel::CheckState::Unchecked));
    assert_eq!(info.value.as_deref(), Some(""));
}

#[test]
fn renders_classic_xp_and_vista() {
    let mut h = harness();
    h.assert_snapshot("datetime_classic");
    #[cfg(feature = "theme-xp")]
    {
        with_theme(&mut h, Theme::xp().expect("XP"));
        h.assert_snapshot("datetime_xp");
    }
    #[cfg(feature = "theme-vista")]
    {
        with_theme(&mut h, Theme::vista().expect("Vista"));
        h.assert_snapshot("datetime_vista");
    }
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn open_drop_down_in_each_theme() {
    let mut h = harness();
    let short = h.app().short;
    let r = rect(&h, short);
    with_theme(&mut h, Theme::xp().expect("XP"));
    h.click(Point::new(r.right() - 9, r.y + 10));
    h.assert_snapshot("datetime_drop_down_xp");
    h.press_key(Key::Escape, Modifiers::NONE);
    with_theme(&mut h, Theme::vista().expect("Vista"));
    h.click(Point::new(r.right() - 9, r.y + 10));
    h.assert_snapshot("datetime_drop_down_vista");
}

#[test]
fn every_day_cell_is_inside_the_calendar() {
    let mut h = harness();
    let calendar = h.app().calendar;
    let themes: &[Option<Theme>] = &[
        None,
        #[cfg(feature = "theme-xp")]
        Some(Theme::xp().expect("XP")),
        #[cfg(feature = "theme-vista")]
        Some(Theme::vista().expect("Vista")),
    ];
    for theme in themes {
        match theme {
            Some(_theme) => {
                #[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
                with_theme(&mut h, _theme.clone());
            }
            None => {
                h.ui().set_theme(Theme::classic());
            }
        }
        h.render();
        let metrics = h
            .ui()
            .theme()
            .map(|theme| *theme.metrics())
            .unwrap_or_default();
        let rect = rect(&h, calendar);
        let cells = h.ui()[calendar].day_cells(&metrics);
        assert_eq!(cells.len(), 42);
        for (date, cell) in cells {
            let cell = cell.translate(rect.origin());
            assert!(
                cell.x >= rect.x
                    && cell.y >= rect.y
                    && cell.right() <= rect.right()
                    && cell.bottom() <= rect.bottom(),
                "{date:?} cell {cell:?} escapes the control {rect:?}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Reference-size snapshots, used to compare against the VM captures
// ---------------------------------------------------------------------------

/// One calendar at the measured size, with nothing else on the form.
#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
struct ReferenceCalendar {
    calendar: Handle<MonthCalendar<()>>,
}

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
impl Application for ReferenceCalendar {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let vista = ui
            .theme()
            .is_some_and(|theme| theme.name().contains("Vista"));
        let (width, height, title) = if vista {
            (176, 143, true)
        } else {
            (160, 129, false)
        };
        // The form is always the Vista calendar's size so the themed 176×143 calendar is
        // not clipped; the XP snapshot uses a 160×129 widget inside it.
        let mut form = ui.form().caption("Calendar").position(4, 4).size(208, 220);
        let calendar = form.add(
            MonthCalendar::new()
                .date(today())
                .today(today())
                .show_title(title)
                .today_circle(false)
                .bounds(8, 8, width, height),
        );
        Self { calendar }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[cfg(feature = "theme-xp")]
#[test]
fn xp_calendar_at_capture_size() {
    let mut h = Harness::<ReferenceCalendar>::new(240, 280).expect("a GPU adapter");
    with_reference_theme(&mut h, Theme::xp().expect("XP"));
    let rect = h.widget_rect(h.app().calendar).expect("shown");
    println!("xp calendar rect: {rect:?}");
    h.assert_snapshot("calendar_xp_at_capture_size");
}

#[cfg(feature = "theme-vista")]
#[test]
fn vista_calendar_at_capture_size() {
    let mut h = Harness::<ReferenceCalendar>::new(240, 280).expect("a GPU adapter");
    with_reference_theme(&mut h, Theme::vista().expect("Vista"));
    let calendar = h.app().calendar;
    h.ui()[calendar].set_show_title(true);
    h.ui()[calendar].set_bounds(8, 8, 176, 143);
    h.render();
    let rect = h.widget_rect(calendar).expect("shown");
    println!("vista calendar rect: {rect:?}");
    h.assert_snapshot("calendar_vista_at_capture_size");
}

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
fn with_reference_theme(h: &mut Harness<ReferenceCalendar>, theme: Theme) {
    h.ui().set_theme_font(
        "bevel XP Sans",
        Font::from_bytes(XP_FONT).expect("the XP strike"),
    );
    h.ui().set_theme_font(
        "bevel Caption Sans",
        Font::from_bytes(CAPTION_FONT).expect("the caption strike"),
    );
    h.ui().set_theme_font(
        "bevel UI Sans",
        Font::from_bytes(VISTA_FONT).expect("the Vista strike"),
    );
    h.ui().set_theme_font(
        "bevel Vista UI Sans",
        Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike"),
    );
    h.ui().set_theme(theme);
}
