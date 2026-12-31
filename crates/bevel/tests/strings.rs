//! Built-in string table and date-control locale: translated menus, buttons and date text.

#![cfg(not(target_arch = "wasm32"))]

use bevel::testing::Harness;
use bevel::{
    Application, Button, Date, DateOrder, DateTimePicker, DtpStyle, Edit, Font, FormId, Handle,
    Locale, MessageButtons, MessageIcon, MonthCalendar, Point, Strings, Ui, Weekday,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Result(bevel::ModalResult),
}

struct StringsApp {
    main: FormId,
    edit: Handle<Edit<Msg>>,
}

impl Application for StringsApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut strings = Strings::default();
        strings.system_menu.close = "&Fermer".into();
        strings.system_menu.restore = "&Restaurer".into();
        strings.edit_menu.undo = "&Annuler".into();
        strings.edit_menu.copy = "&Copier".into();
        strings.edit_menu.select_all = "Tout &sélectionner".into();
        strings.buttons.ok = "Valider".into();
        strings.buttons.cancel = "Annuler".into();
        ui.set_strings(strings);
        let mut form = ui.form().caption("Fenêtre").size(400, 300);
        let edit = form.add(
            Edit::new("bonjour")
                .bounds(10, 10, 200, 21)
                .on_change(|_| Msg::Result(bevel::ModalResult::Ok)),
        );
        Self {
            main: form.id(),
            edit,
        }
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn harness() -> Harness<StringsApp> {
    Harness::new(520, 400).expect("a GPU adapter")
}

#[test]
fn translated_strings_appear_in_the_system_menu() {
    let mut h = harness();
    h.right_click(Point::new(150, 15));
    let items: Vec<String> = h.menu_items().into_iter().map(|(text, _)| text).collect();
    assert!(items.contains(&"&Restaurer".to_owned()), "{items:?}");
    assert!(items.contains(&"&Fermer".to_owned()), "{items:?}");
}

#[test]
fn translated_strings_appear_in_the_edit_context_menu() {
    let mut h = harness();
    let edit = h.app().edit;
    let rect = h.widget_rect(edit).expect("the edit is shown");
    h.right_click(Point::new(rect.x + 20, rect.y + 10));
    let items: Vec<String> = h.menu_items().into_iter().map(|(text, _)| text).collect();
    assert_eq!(
        items,
        [
            "&Annuler",
            "Cu&t",
            "&Copier",
            "&Paste",
            "&Delete",
            "Tout &sélectionner"
        ]
    );
}

#[test]
fn translated_strings_appear_on_message_box_buttons() {
    let mut h = harness();
    let main = h.app().main;
    h.ui().message_dialog(
        main,
        "Continuer ?",
        "Boîte",
        MessageIcon::Question,
        MessageButtons::OkCancel,
        Msg::Result,
    );
    h.render();
    let captions: Vec<String> = h
        .widgets::<Button<Msg>>()
        .into_iter()
        .map(|handle| h.ui()[handle].caption().to_owned())
        .collect();
    assert!(captions.contains(&"Valider".to_owned()), "{captions:?}");
    assert!(captions.contains(&"Annuler".to_owned()), "{captions:?}");
    assert!(!captions.contains(&"OK".to_owned()), "{captions:?}");
}

struct CalendarApp;

impl Application for CalendarApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        ui.set_locale(Locale::default().first_weekday(Weekday::Monday));
        let date = Date::new(2026, 12, 12);
        let mut form = ui.form().caption("Calendar").position(4, 4).size(208, 220);
        form.add(
            MonthCalendar::new()
                .with_date(date)
                .today(date)
                .bounds(8, 8, 160, 147),
        );
        Self
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn monday_first_month_calendar_snapshot() {
    let mut h = Harness::<CalendarApp>::new(240, 280).expect("a GPU adapter");
    h.assert_snapshot("month_calendar_monday_first");
}

struct PickerApp {
    picker: Handle<DateTimePicker<()>>,
}

impl Application for PickerApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        ui.set_locale(
            Locale::default()
                .date_order(DateOrder::Dmy)
                .date_separator("."),
        );
        let mut form = ui.form().caption("Date").position(4, 4).size(240, 80);
        let picker = form.add(
            DateTimePicker::new(DtpStyle::ShortDate)
                .with_date(Some(Date::new(2026, 3, 7)))
                .bounds(8, 8, 145, 21),
        );
        Self { picker }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn dmy_short_date_picker_text() {
    let h = Harness::<PickerApp>::new(260, 100).expect("a GPU adapter");
    let picker = h.app().picker;
    let info = h.accessible(picker).expect("picker info");
    assert_eq!(info.value.as_deref(), Some("7.3.2026"));
}
