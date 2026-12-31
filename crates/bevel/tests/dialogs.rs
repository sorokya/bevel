//! Message boxes and modal forms: layout against the Win98 measurements, the icons, button
//! sets, Enter, Esc, accelerators, the grayed close button, and blocking the owner.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, BorderStyle, Button, Edit, FormId, Handle, Key, MessageButtons, MessageIcon,
    ModalResult, Modifiers, Point, Scheme, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Clicked,
    Result(ModalResult),
}

struct Dialogs {
    log: Vec<Msg>,
    main: FormId,
    button: Handle<Button<Msg>>,
    edit: Handle<Edit<Msg>>,
}

impl Application for Dialogs {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Owner").position(4, 4).size(300, 200);
        let button = form.add(
            Button::new("Click")
                .bounds(8, 8, 75, 25)
                .on_click(Msg::Clicked),
        );
        let edit = form.add(Edit::new("").bounds(8, 40, 121, 21));
        Self {
            log: Vec::new(),
            main: form.id(),
            button,
            edit,
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<Dialogs> {
    Harness::new(520, 360).expect("a GPU adapter")
}

fn message_box(
    h: &mut Harness<Dialogs>,
    text: &str,
    icon: MessageIcon,
    buttons: MessageButtons,
) -> FormId {
    let main = h.app().main;
    let id = h
        .ui()
        .message_dialog(main, text, "Message", icon, buttons, Msg::Result);
    h.render();
    id
}

#[test]
fn message_box_layout_matches_win98() {
    let mut h = harness();
    let id = message_box(
        &mut h,
        "The file could not be found.",
        MessageIcon::Error,
        MessageButtons::Ok,
    );
    let r = h.form_rect(id).unwrap();
    // Centered on the screen (the 520×360 desktop).
    assert_eq!(r.x, (520 - r.width) / 2);
    assert_eq!(r.y, (360 - r.height) / 2);
    // One line of text: the button 17 px under the icon (client y 60), 11 px above the
    // bottom; the frame is 3 px with an 18 px caption and the line under it.
    assert_eq!(r.height, 22 + 60 + 23 + 11 + 3);
    h.assert_snapshot("message_box_error");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("message_box_error_classic");
}

#[test]
fn icons_and_button_sets() {
    let mut h = harness();
    let cases = [
        (
            MessageIcon::Warning,
            MessageButtons::YesNoCancel,
            "message_box_warning",
        ),
        (
            MessageIcon::Information,
            MessageButtons::OkCancel,
            "message_box_information",
        ),
        (
            MessageIcon::Question,
            MessageButtons::YesNo,
            "message_box_question",
        ),
        (
            MessageIcon::None,
            MessageButtons::AbortRetryIgnore,
            "message_box_plain",
        ),
    ];
    for (icon, buttons, name) in cases {
        let id = message_box(
            &mut h,
            "Save changes to the document before closing?\nYour changes will be lost if you don't save them.",
            icon,
            buttons,
        );
        h.assert_snapshot(name);
        h.ui().close(id);
        h.render();
    }
}

#[test]
fn enter_clicks_the_default_button_and_the_owner_comes_back() {
    let mut h = harness();
    let id = message_box(
        &mut h,
        "Done.",
        MessageIcon::Information,
        MessageButtons::OkCancel,
    );
    h.press_key(Key::Enter, Modifiers::NONE);
    h.render();
    assert_eq!(h.app().log, [Msg::Result(ModalResult::Ok)]);
    assert!(h.form_rect(id).is_none(), "closed");
    // The owner takes keys again.
    let edit = h.app().edit;
    h.focus_widget(edit);
    h.type_text("ok");
    assert_eq!(h.ui()[edit].text(), "ok");
}

#[test]
fn the_owner_is_blocked() {
    let mut h = harness();
    let main = h.app().main;
    let edit = h.app().edit;
    h.focus_widget(edit);
    let id = message_box(
        &mut h,
        "Wait.",
        MessageIcon::Warning,
        MessageButtons::OkCancel,
    );
    let button = h.widget_rect(h.app().button).unwrap();
    // Clicks and keys don't reach the owner.
    h.click(button.origin() + Point::new(10, 10));
    h.type_text("x");
    assert!(h.app().log.is_empty());
    assert_eq!(h.ui()[edit].text(), "");
    // The owner's caption can't be dragged either.
    let owner = h.form_rect(main).unwrap();
    h.drag(
        owner.origin() + Point::new(40, 10),
        owner.origin() + Point::new(80, 50),
    );
    assert_eq!(h.form_rect(main).unwrap(), owner);
    // Esc gives Cancel.
    h.press_key(Key::Escape, Modifiers::NONE);
    h.render();
    assert_eq!(h.app().log, [Msg::Result(ModalResult::Cancel)]);
    assert!(h.form_rect(id).is_none());
    h.click(button.origin() + Point::new(10, 10));
    assert_eq!(h.app().log.last(), Some(&Msg::Clicked));
}

#[test]
fn yes_no_has_no_cancel() {
    let mut h = harness();
    let id = message_box(
        &mut h,
        "Really?",
        MessageIcon::Question,
        MessageButtons::YesNo,
    );
    h.press_key(Key::Escape, Modifiers::NONE);
    let r = h.form_rect(id).unwrap();
    // The grayed close button: 2 px in from the caption's right, 2 px down.
    h.click(Point::new(r.right() - 3 - 2 - 8, r.y + 3 + 2 + 7));
    h.press_key(
        Key::F(4),
        Modifiers {
            alt: true,
            ..Modifiers::NONE
        },
    );
    h.render();
    assert!(h.app().log.is_empty());
    assert!(h.form_rect(id).is_some());
    // N is the No button's accelerator.
    h.press_key(Key::Char('n'), Modifiers::NONE);
    h.render();
    assert_eq!(h.app().log, [Msg::Result(ModalResult::No)]);
}

#[test]
fn the_close_button_gives_cancel() {
    let mut h = harness();
    let id = message_box(
        &mut h,
        "Retry?",
        MessageIcon::Error,
        MessageButtons::RetryCancel,
    );
    let r = h.form_rect(id).unwrap();
    h.click(Point::new(r.right() - 3 - 2 - 8, r.y + 3 + 2 + 7));
    h.render();
    assert_eq!(h.app().log, [Msg::Result(ModalResult::Cancel)]);
}

#[test]
fn modal_forms_and_closing_the_owner() {
    let mut h = harness();
    let main = h.app().main;
    let mut form = h
        .ui()
        .form()
        .caption("Options")
        .size(200, 120)
        .border(BorderStyle::Dialog)
        .modal(main)
        .centered()
        .on_result(Msg::Result);
    let ok = form.add(
        Button::new("OK")
            .bounds(16, 50, 75, 23)
            .default(true)
            .modal_result(ModalResult::Ok),
    );
    let dialog = form.id();
    h.render();
    assert!(h.ui().has_modal(main));
    h.assert_snapshot("modal_dialog");
    h.click_widget(ok);
    h.render();
    assert_eq!(h.app().log, [Msg::Result(ModalResult::Ok)]);
    assert!(h.form_rect(dialog).is_none());
    assert!(!h.ui().has_modal(main));

    // Closing the owner closes its modal form.
    let id = message_box(&mut h, "Bye.", MessageIcon::None, MessageButtons::Ok);
    let second = h.ui().form().caption("Other").size(150, 100).id();
    h.ui().close(main);
    h.render();
    assert!(h.form_rect(id).is_none());
    assert!(h.form_rect(second).is_some());
}

#[test]
fn nested_modals_trace_their_owners_and_close_with_them() {
    let mut h = harness();
    let main = h.app().main;
    let dialog = h
        .ui()
        .form()
        .caption("Middle")
        .size(180, 100)
        .modal(main)
        .on_result(Msg::Result)
        .id();
    h.render();
    let inner = h.ui().message_dialog(
        dialog,
        "Nested.",
        "Inner",
        MessageIcon::None,
        MessageButtons::Ok,
        Msg::Result,
    );
    h.render();
    assert_eq!(h.ui().form_parent(dialog), Some(main));
    assert_eq!(h.ui().form_parent(inner), Some(dialog));
    assert_eq!(h.ui().form_children(main), vec![dialog]);
    assert_eq!(h.ui().form_children(dialog), vec![inner]);
    assert!(h.ui().has_modal(main));

    // Closing the middle form closes the message box above it and leaves main usable.
    h.ui().close(dialog);
    h.render();
    assert!(h.form_rect(dialog).is_none());
    assert!(h.form_rect(inner).is_none());
    assert!(!h.ui().has_modal(main));

    // Reopening under the same owner has fresh ids and the right parent chain.
    let reopened = h
        .ui()
        .form()
        .caption("Middle")
        .size(180, 100)
        .modal(main)
        .on_result(Msg::Result)
        .id();
    h.render();
    assert_ne!(reopened, dialog);
    assert_eq!(h.ui().form_parent(reopened), Some(main));
    assert_eq!(h.ui().form_children(main), vec![reopened]);
    assert!(h.form_rect(inner).is_none());

    // Closing the main owner closes the reopened modal too.
    h.ui().close(main);
    h.render();
    assert!(h.form_rect(reopened).is_none());
    assert!(h.form_rect(main).is_none());
}

#[test]
fn clicking_a_blocked_owner_activates_the_innermost_modal() {
    let mut h = harness();
    let main = h.app().main;
    let mut form = h
        .ui()
        .form()
        .caption("Middle")
        .position(30, 30)
        .size(180, 110)
        .modal(main)
        .on_result(Msg::Result);
    form.add(
        Button::new("Cancel")
            .bounds(16, 60, 75, 23)
            .cancel(true)
            .modal_result(ModalResult::Cancel),
    );
    let dialog = form.id();
    h.render();
    let inner = h.ui().message_dialog(
        dialog,
        "Nested.",
        "Inner",
        MessageIcon::None,
        MessageButtons::Ok,
        Msg::Result,
    );
    h.render();

    // Click an exposed part of the blocked owner: the innermost modal gets the keyboard.
    let owner_point = Point::new(8, 195);
    h.click(owner_point);
    h.press_key(Key::Enter, Modifiers::NONE);
    h.render();
    assert_eq!(h.app().log, [Msg::Result(ModalResult::Ok)]);
    assert!(h.form_rect(inner).is_none());
    assert!(h.form_rect(dialog).is_some());

    // Clicking the owner again activates the middle modal, not the owner.
    h.click(owner_point);
    h.press_key(Key::Escape, Modifiers::NONE);
    h.render();
    assert_eq!(h.app().log.last(), Some(&Msg::Result(ModalResult::Cancel)));
    assert!(h.form_rect(dialog).is_none());
    assert!(!h.ui().has_modal(main));
}
