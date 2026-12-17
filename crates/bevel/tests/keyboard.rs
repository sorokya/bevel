//! M1 behavior through `bevel::testing::Harness`: containers, keyboard navigation,
//! accelerators, default and cancel buttons, check boxes, radio buttons and the edit box.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, BorderStyle, Button, Canvas, CheckBox, CheckState, Column, ComboBox, ComboStyle,
    ComponentPalette, DateTimePicker, DockHost, DockPanel, DtpStyle, Edit, FormId, Grid,
    GridColumn, GroupBox, Handle, Key, Label, LinkLabel, ListBox, ListItem, ListView,
    ListViewStyle, Memo, Menu, MenuBarPreview, MenuItem, Modifiers, MonthCalendar, PageControl,
    PaletteItem, PalettePage, Panel, PickList, Point, PropertyGrid, PropertyRow, RadioButton,
    ScrollBar, Shortcut, SpinEdit, TabControl, TrackBar, TreeNode, TreeView, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Name(String),
    Bold(bool),
    Size(&'static str),
    Ok,
    Cancel,
    Apply,
    FunctionKey,
}

struct Dialog {
    form: FormId,
    name: Handle<Edit<Msg>>,
    bold: Handle<CheckBox<Msg>>,
    small: Handle<RadioButton<Msg>>,
    medium: Handle<RadioButton<Msg>>,
    large: Handle<RadioButton<Msg>>,
    ok: Handle<Button<Msg>>,
    cancel: Handle<Button<Msg>>,
    apply: Handle<Button<Msg>>,
    log: Vec<Msg>,
}

impl Application for Dialog {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Font").position(10, 10).size(300, 200);
        form = form
            .on_key(|event| (event.pressed && event.key == Key::F(7)).then_some(Msg::FunctionKey));
        form.add(Label::new("&Name:").bounds(8, 11, 40, 13));
        let name = form.add(
            Edit::new("Arial")
                .bounds(56, 8, 140, 21)
                .on_change(Msg::Name),
        );
        let bold = form.add(
            CheckBox::new("&Bold")
                .bounds(8, 36, 80, 17)
                .on_change(Msg::Bold),
        );
        let group = form.add(GroupBox::new("&Size").bounds(8, 58, 140, 82));
        let small = form.add_to(
            group,
            RadioButton::new("S&mall")
                .bounds(8, 16, 100, 17)
                .on_select(Msg::Size("small")),
        );
        let medium = form.add_to(
            group,
            RadioButton::new("Me&dium")
                .bounds(8, 36, 100, 17)
                .checked(true)
                .on_select(Msg::Size("medium")),
        );
        let large = form.add_to(
            group,
            RadioButton::new("&Large")
                .bounds(8, 56, 100, 17)
                .on_select(Msg::Size("large")),
        );
        let panel = form.add(Panel::new().bounds(156, 58, 128, 82));
        let ok = form.add_to(
            panel,
            Button::new("OK")
                .bounds(8, 6, 75, 23)
                .default(true)
                .on_click(Msg::Ok),
        );
        let cancel = form.add_to(
            panel,
            Button::new("Cancel")
                .bounds(8, 30, 75, 23)
                .cancel(true)
                .on_click(Msg::Cancel),
        );
        let apply = form.add_to(
            panel,
            Button::new("&Apply")
                .bounds(8, 54, 75, 23)
                .on_click(Msg::Apply),
        );
        let form = form.id();
        Dialog {
            form,
            name,
            bold,
            small,
            medium,
            large,
            ok,
            cancel,
            apply,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<Dialog> {
    Harness::new(320, 240).expect("a GPU adapter (or a software one)")
}

/// The modifier for clipboard and undo shortcuts: Command on macOS, Ctrl elsewhere.
fn command() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers {
            logo: true,
            ..Modifiers::NONE
        }
    } else {
        Modifiers::CTRL
    }
}

fn press(harness: &mut Harness<Dialog>, key: Key) {
    harness.press_key(key, Modifiers::NONE);
}

#[test]
fn the_first_tab_stop_has_the_focus_when_the_form_opens() {
    let harness = harness();
    let name = harness.app().name;
    assert!(harness.has_focus(name));
}

#[test]
fn a_form_key_handler_runs_when_the_focused_control_declines_the_key() {
    let mut h = harness();
    let name = h.app().name;
    h.focus_widget(name);
    press(&mut h, Key::F(7));
    assert_eq!(
        h.app().log,
        [Msg::FunctionKey],
        "the tool window's accelerator works while the edit box has focus"
    );
    press(&mut h, Key::F(8));
    assert_eq!(h.app().log, [Msg::FunctionKey], "other keys are declined");
}

#[test]
fn tab_walks_the_tab_order_into_containers_and_wraps() {
    let mut h = harness();
    let app = (
        h.app().bold,
        h.app().medium,
        h.app().ok,
        h.app().cancel,
        h.app().apply,
        h.app().name,
    );
    press(&mut h, Key::Tab);
    assert!(h.has_focus(app.0), "the check box");
    press(&mut h, Key::Tab);
    assert!(
        h.has_focus(app.1),
        "only the checked radio button is a tab stop"
    );
    press(&mut h, Key::Tab);
    assert!(h.has_focus(app.2));
    press(&mut h, Key::Tab);
    assert!(h.has_focus(app.3));
    press(&mut h, Key::Tab);
    assert!(h.has_focus(app.4));
    press(&mut h, Key::Tab);
    assert!(h.has_focus(app.5), "wraps around to the edit box");
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert!(h.has_focus(app.4), "Shift+Tab goes back");
}

#[test]
fn arrow_keys_move_among_radio_buttons_and_check_them() {
    let mut h = harness();
    let (small, medium, large) = (h.app().small, h.app().medium, h.app().large);
    h.focus_widget(medium);
    press(&mut h, Key::Down);
    assert!(h.has_focus(large));
    assert!(h.ui()[large].is_checked());
    assert!(!h.ui()[medium].is_checked());
    press(&mut h, Key::Down);
    assert!(h.has_focus(small), "wraps within the group box");
    assert!(h.ui()[small].is_checked());
    assert_eq!(h.app().log, [Msg::Size("large"), Msg::Size("small")]);
    h.assert_snapshot("keyboard_radio");
}

#[test]
fn clicking_a_radio_button_unchecks_its_siblings() {
    let mut h = harness();
    let (small, medium) = (h.app().small, h.app().medium);
    h.click_widget(small);
    assert!(h.ui()[small].is_checked());
    assert!(!h.ui()[medium].is_checked());
    // Checking from the app (no message) unchecks the siblings too, as in VCL.
    h.ui()[medium].set_checked(true);
    h.render();
    assert!(!h.ui()[small].is_checked());
    assert_eq!(h.app().log, [Msg::Size("small")]);
}

#[test]
fn alt_accelerators_click_check_and_focus() {
    let mut h = harness();
    let (bold, large, name) = (h.app().bold, h.app().large, h.app().name);
    // Start outside the edit box: on macOS Option+letter types there instead.
    let medium = h.app().medium;
    h.focus_widget(medium);
    h.press_key(Key::Char('b'), Modifiers::ALT);
    assert!(h.ui()[bold].is_checked());
    assert!(h.has_focus(bold));
    h.press_key(Key::Char('l'), Modifiers::ALT);
    assert!(h.ui()[large].is_checked());
    h.press_key(Key::Char('a'), Modifiers::ALT);
    // A label's accelerator focuses the edit box after it.
    h.press_key(Key::Char('n'), Modifiers::ALT);
    assert!(h.has_focus(name));
    assert_eq!(
        h.app().log,
        [Msg::Bold(true), Msg::Size("large"), Msg::Apply]
    );
}

#[test]
fn plain_letters_are_accelerators_unless_the_focus_takes_characters() {
    let mut h = harness();
    let (name, bold) = (h.app().name, h.app().bold);
    // The edit box has the focus: 'b' is typed, not an accelerator.
    h.type_text("b");
    assert!(!h.ui()[bold].is_checked());
    assert_eq!(
        h.ui()[name].text(),
        "b",
        "tabbing in selected all; typing replaced it"
    );
    h.focus_widget(bold);
    press(&mut h, Key::Char('a'));
    assert_eq!(h.app().log.last(), Some(&Msg::Apply));
}

#[test]
fn enter_clicks_the_default_button_and_esc_the_cancel_button() {
    let mut h = harness();
    press(&mut h, Key::Enter);
    press(&mut h, Key::Escape);
    assert_eq!(h.app().log, [Msg::Ok, Msg::Cancel]);
}

#[test]
fn a_focused_button_takes_over_enter_and_the_default_outline() {
    let mut h = harness();
    let apply = h.app().apply;
    h.focus_widget(apply);
    press(&mut h, Key::Enter);
    assert_eq!(h.app().log, [Msg::Apply]);
    h.assert_snapshot("keyboard_focused_button");
}

#[test]
fn space_clicks_buttons_and_toggles_check_boxes() {
    let mut h = harness();
    let (bold, cancel) = (h.app().bold, h.app().cancel);
    h.focus_widget(bold);
    press(&mut h, Key::Space);
    h.focus_widget(cancel);
    press(&mut h, Key::Space);
    assert_eq!(h.app().log, [Msg::Bold(true), Msg::Cancel]);
}

#[test]
fn disabled_widgets_are_skipped() {
    let mut h = harness();
    let (bold, medium) = (h.app().bold, h.app().medium);
    h.ui()[bold].set_enabled(false);
    press(&mut h, Key::Tab);
    assert!(h.has_focus(medium));
    h.press_key(Key::Char('b'), Modifiers::ALT);
    assert!(!h.ui()[bold].is_checked());
}

#[test]
fn keyboard_cues_appear_once_the_keyboard_is_used() {
    let mut h = harness();
    h.assert_snapshot("cues_hidden");
    press(&mut h, Key::Tab);
    // Tab reveals focus rectangles; Alt reveals underlines.
    h.press_key(Key::Alt, Modifiers::ALT);
    h.assert_snapshot("cues_shown");
}

#[test]
fn edit_typing_selection_and_undo() {
    let mut h = harness();
    let name = h.app().name;
    // Tabbing in selected everything, so typing replaces it.
    h.type_text("Times");
    assert_eq!(h.ui()[name].text(), "Times");
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::SHIFT);
    h.press_key(Key::Right, Modifiers::SHIFT);
    assert_eq!(h.ui()[name].selected_text(), "Ti");
    h.press_key(Key::Backspace, Modifiers::NONE);
    assert_eq!(h.ui()[name].text(), "mes");
    h.press_key(Key::Char('z'), command());
    assert_eq!(h.ui()[name].text(), "Times");
    h.press_key(Key::Char('z'), command());
    assert_eq!(h.ui()[name].text(), "mes", "a second undo redoes");
    let changes = h
        .app()
        .log
        .iter()
        .filter(|m| matches!(m, Msg::Name(_)))
        .count();
    assert_eq!(changes, 8, "every user change is reported");
}

#[test]
fn edit_clipboard() {
    let mut h = harness();
    let name = h.app().name;
    let command = command();
    h.press_key(Key::Char('c'), command);
    assert_eq!(h.clipboard(), "Arial");
    h.press_key(Key::End, Modifiers::NONE);
    h.set_clipboard("ic\nignored");
    h.press_key(Key::Char('v'), command);
    assert_eq!(
        h.ui()[name].text(),
        "Arialic",
        "pastes up to the line break"
    );
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::End, Modifiers::SHIFT);
    h.press_key(Key::Delete, Modifiers::SHIFT);
    assert_eq!(h.ui()[name].text(), "");
    assert_eq!(h.clipboard(), "Arialic", "Shift+Del cuts");
}

#[test]
fn option_letters_type_in_text_boxes_on_macos_only() {
    let mut h = harness();
    let (name, bold) = (h.app().name, h.app().bold);
    h.press_key(Key::Char('b'), Modifiers::ALT);
    assert_eq!(h.ui()[bold].is_checked(), !cfg!(target_os = "macos"));
    assert_eq!(h.has_focus(name), cfg!(target_os = "macos"));
}

#[test]
#[cfg_attr(
    target_os = "macos",
    ignore = "Option+N types in the edit box on macOS"
)]
fn an_accelerator_onto_the_focused_edit_box_selects_its_text() {
    let mut h = harness();
    let name = h.app().name;
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[name].selected_text(), "");
    h.press_key(Key::Char('n'), Modifiers::ALT);
    assert_eq!(h.ui()[name].selected_text(), "Arial");
}

#[test]
fn edit_mouse_selection() {
    let mut h = harness();
    let name = h.app().name;
    h.ui()[name].set_text("one two three");
    let rect = h.widget_rect(name).unwrap();
    // Double-clicking the second word selects it and the space after it.
    let x = rect.x + 3 + 30;
    h.double_click(Point::new(x, rect.y + 10));
    assert_eq!(h.ui()[name].selected_text(), "two ");
    // Click then drag selects a range.
    h.drag(
        Point::new(rect.x + 4, rect.y + 10),
        Point::new(rect.x + 3 + 21, rect.y + 10),
    );
    assert_eq!(h.ui()[name].selected_text(), "one ");
    h.assert_snapshot("edit_selection");
}

#[test]
fn ime_composition_shows_at_the_caret_and_commits() {
    let mut h = harness();
    let name = h.app().name;
    h.press_key(Key::End, Modifiers::NONE);
    h.ime_preedit("ka");
    assert_eq!(
        h.ui()[name].text(),
        "Arial",
        "composition text isn't committed"
    );
    assert_eq!(h.ui()[name].preedit_text(), "ka", "the preedit is shown");
    h.ime_commit("か");
    assert_eq!(h.ui()[name].text(), "Arialか");
    assert_eq!(h.ui()[name].preedit_text(), "", "the preedit is cleared");
    assert_eq!(h.ui()[name].caret(), 6);
}

#[test]
fn an_empty_preedit_cancels_composition() {
    let mut h = harness();
    let name = h.app().name;
    h.press_key(Key::End, Modifiers::NONE);
    h.ime_preedit("ka");
    h.ime_preedit("");
    assert_eq!(h.ui()[name].preedit_text(), "");
    assert_eq!(h.ui()[name].text(), "Arial", "cancel commits nothing");
}

#[test]
fn a_composed_dead_key_inserts_once() {
    let mut h = harness();
    let name = h.app().name;
    h.press_key(Key::End, Modifiers::NONE);
    // A dead acute has no text; the next key carries the composed character.
    h.press_key_text(Key::Other, None);
    h.press_key_text(Key::Char('e'), Some("é"));
    assert_eq!(h.ui()[name].text(), "Arialé");
    assert_eq!(h.ui()[name].caret(), 6);
}

#[test]
fn a_dead_key_and_space_insert_the_accent() {
    let mut h = harness();
    let name = h.app().name;
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key_text(Key::Other, None);
    h.press_key_text(Key::Space, Some("´"));
    assert_eq!(h.ui()[name].text(), "Arial´");
}

#[test]
fn widgets_report_role_name_and_state() {
    let h = harness();
    let bold = h.find::<CheckBox<Msg>>("Bold").expect("found by name");
    assert_eq!(bold, h.app().bold);
    let info = h.accessible(bold).unwrap();
    assert_eq!(info.role, bevel::Role::CheckBox);
    assert_eq!(info.checked, Some(CheckState::Unchecked));
    let name = h.accessible(h.app().name).unwrap();
    assert_eq!(name.value.as_deref(), Some("Arial"));
}

#[test]
fn renders_in_both_built_in_schemes() {
    let mut h = harness();
    let form = h.app().form;
    let _ = form;
    h.assert_snapshot("font_dialog_standard");
    h.ui().set_scheme(bevel::Scheme::windows_classic());
    h.assert_snapshot("font_dialog_classic");
}

// --- Accelerator priority in text controls ---------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum AccelMsg {
    MenuUndo,
    MenuRedo,
    MenuCopy,
    FormKey,
}

struct Accel<const FIRST: bool> {
    form: FormId,
    edit: Handle<Edit<AccelMsg>>,
    memo: Handle<Memo<AccelMsg>>,
    spin: Handle<SpinEdit<AccelMsg>>,
    log: Vec<AccelMsg>,
}

fn accel_menu() -> Menu<AccelMsg> {
    Menu::new().submenu(
        "&Edit",
        Menu::new()
            .item(
                MenuItem::new("&Undo")
                    .shortcut(Shortcut::command('z'))
                    .on_click(AccelMsg::MenuUndo),
            )
            .item(
                MenuItem::new("&Redo")
                    .shortcut(Shortcut::command('y'))
                    .on_click(AccelMsg::MenuRedo),
            )
            .item(
                MenuItem::new("&Copy")
                    .shortcut(Shortcut::command('c'))
                    .on_click(AccelMsg::MenuCopy),
            ),
    )
}

fn is_command_shift_z(event: &bevel::KeyEvent) -> bool {
    let command = if cfg!(target_os = "macos") {
        event.modifiers.logo
    } else {
        event.modifiers.ctrl
    };
    event.pressed && command && event.modifiers.shift && event.key == Key::Char('z')
}

impl<const FIRST: bool> Application for Accel<FIRST> {
    type Message = AccelMsg;

    fn init(ui: &mut Ui<AccelMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Accelerators")
            .position(10, 10)
            .size(360, 240)
            .menu(accel_menu())
            .accelerators_first(FIRST)
            .on_key(|event| is_command_shift_z(event).then_some(AccelMsg::FormKey));
        let edit = form.add(Edit::new("abc").bounds(8, 8, 180, 21));
        let memo = form.add(Memo::new("xyz").bounds(8, 36, 180, 80));
        let spin = form.add(SpinEdit::new().value(5).bounds(200, 8, 121, 21));
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .bounds(200, 40, 75, 25)
                .on_click(AccelMsg::FormKey),
        );
        let form = form.id();
        Self {
            form,
            edit,
            memo,
            spin,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: AccelMsg, _ui: &mut Ui<AccelMsg>) {
        self.log.push(message);
    }
}

fn accel_harness<const FIRST: bool>() -> Harness<Accel<FIRST>> {
    Harness::new(400, 280).expect("a GPU adapter")
}

/// Default (accelerators_first off): a focused Edit or Memo keeps Ctrl+Z and Ctrl+C; the
/// menu with matching shortcuts does not fire.
#[test]
fn accelerators_run_after_text_controls_by_default() {
    let mut h = accel_harness::<false>();
    let (edit, memo, spin) = (h.app().edit, h.app().memo, h.app().spin);
    let command = command();
    h.focus_widget(edit);
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("d");
    assert_eq!(h.ui()[edit].text(), "abcd");
    h.press_key(Key::Char('z'), command);
    assert_eq!(h.ui()[edit].text(), "abc", "the edit's local undo ran");
    assert!(h.app().log.is_empty(), "the menu Undo did not fire");
    h.ui()[edit].select(0, 3);
    h.press_key(Key::Char('c'), command);
    assert_eq!(h.clipboard(), "abc");
    assert!(h.app().log.is_empty(), "the menu Copy did not fire");

    h.focus_widget(memo);
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("d");
    h.press_key(Key::Char('z'), command);
    assert_eq!(h.ui()[memo].text(), "xyz", "the memo's local undo ran");
    assert!(h.app().log.is_empty());

    h.focus_widget(spin);
    h.press_key(Key::Char('z'), command);
    assert!(h.app().log.is_empty(), "the spin edit kept Ctrl+Z local");
}

/// With accelerators_first(true), Ctrl+Z and Ctrl+Y reach the menu before a focused text
/// control, while clipboard keys and plain typing stay local.
#[test]
fn accelerators_first_routes_undo_to_the_menu() {
    let mut h = accel_harness::<true>();
    let (edit, memo, spin) = (h.app().edit, h.app().memo, h.app().spin);
    let command = command();
    h.focus_widget(edit);
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("d");
    assert_eq!(h.ui()[edit].text(), "abcd");
    h.press_key(Key::Char('z'), command);
    assert_eq!(h.app().log, [AccelMsg::MenuUndo]);
    assert_eq!(h.ui()[edit].text(), "abcd", "the edit's undo was skipped");
    h.press_key(Key::Char('y'), command);
    assert_eq!(h.app().log, [AccelMsg::MenuUndo, AccelMsg::MenuRedo]);

    // Ctrl+Shift+Z has no menu shortcut, so the form's on_key handler gets it before the
    // edit's local undo.
    let shift_command = Modifiers {
        shift: true,
        ..command
    };
    h.press_key(Key::Char('z'), shift_command);
    assert_eq!(
        h.app().log,
        [AccelMsg::MenuUndo, AccelMsg::MenuRedo, AccelMsg::FormKey]
    );
    assert_eq!(h.ui()[edit].text(), "abcd");

    // Ctrl+C stays with the edit even though the menu has a Copy shortcut.
    h.ui()[edit].select(0, 4);
    h.set_clipboard("");
    h.press_key(Key::Char('c'), command);
    assert_eq!(h.clipboard(), "abcd");
    assert_eq!(h.app().log.len(), 3, "the menu Copy did not fire");

    // Plain typing still goes to the edit.
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("e");
    assert_eq!(h.ui()[edit].text(), "abcde");
    assert_eq!(h.app().log.len(), 3);

    // A Memo gets the same rule.
    h.focus_widget(memo);
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("d");
    h.press_key(Key::Char('z'), command);
    assert_eq!(h.app().log.last(), Some(&AccelMsg::MenuUndo));
    assert_eq!(h.ui()[memo].text(), "xyzd");

    // SpinEdit's embedded edit also gives way while accelerators_first is on.
    h.focus_widget(spin);
    h.press_key(Key::Char('z'), command);
    assert_eq!(h.app().log.last(), Some(&AccelMsg::MenuUndo));
}

/// With accelerators_first on but no matching menu shortcut or form handler, the text
/// control's own undo still runs.
#[test]
fn accelerators_first_falls_back_to_local_undo_when_nothing_matches() {
    let mut h = accel_harness::<true>();
    let (form, edit) = (h.app().form, h.app().edit);
    let command = command();
    h.focus_widget(edit);
    h.press_key(Key::End, Modifiers::NONE);
    h.type_text("d");
    h.ui().set_menu(form, None);
    h.press_key(Key::Char('z'), command);
    assert_eq!(h.ui()[edit].text(), "abc", "the edit's local undo ran");
    assert!(h.app().log.is_empty());
}

// --- Esc reaches the focused widget, then the form, then the cancel button ---------------

#[derive(Debug, Clone, PartialEq)]
enum EscMsg {
    Clear,
    FormEscape,
    Cancel,
}

struct EscEdit {
    edit: Handle<Edit<EscMsg>>,
    log: Vec<EscMsg>,
}

impl Application for EscEdit {
    type Message = EscMsg;

    fn init(ui: &mut Ui<EscMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Esc edit")
            .position(10, 10)
            .size(260, 120)
            .on_key(|event| {
                (event.pressed && event.key == Key::Escape).then_some(EscMsg::FormEscape)
            });
        let edit = form.add(
            Edit::new("filter")
                .on_escape(EscMsg::Clear)
                .bounds(8, 8, 160, 21),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .bounds(8, 60, 75, 25)
                .on_click(EscMsg::Cancel),
        );
        Self {
            edit,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: EscMsg, ui: &mut Ui<EscMsg>) {
        if message == EscMsg::Clear {
            ui[self.edit].set_text("");
        }
        self.log.push(message);
    }
}

struct EscForm {
    edit: Handle<Edit<EscMsg>>,
    log: Vec<EscMsg>,
}

impl Application for EscForm {
    type Message = EscMsg;

    fn init(ui: &mut Ui<EscMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Esc form")
            .position(10, 10)
            .size(260, 120)
            .on_key(|event| {
                (event.pressed && event.key == Key::Escape).then_some(EscMsg::FormEscape)
            });
        let edit = form.add(Edit::new("plain").bounds(8, 8, 160, 21));
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .bounds(8, 60, 75, 25)
                .on_click(EscMsg::Cancel),
        );
        Self {
            edit,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: EscMsg, _ui: &mut Ui<EscMsg>) {
        self.log.push(message);
    }
}

/// Esc goes to the focused Edit's `on_escape` before the form handler and the Cancel button.
#[test]
fn edit_on_escape_handles_esc_before_the_form_and_cancel_button() {
    let mut h = Harness::<EscEdit>::new(300, 160).expect("a GPU adapter");
    let edit = h.app().edit;
    assert!(h.has_focus(edit));
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app().log, [EscMsg::Clear]);
    assert_eq!(h.ui()[edit].text(), "", "the app cleared the filter");
}

/// When the focused Edit declines Esc, the form's `on_key` handler gets it before the
/// dialog's Cancel button.
#[test]
fn form_on_key_handles_esc_before_the_cancel_button() {
    let mut h = Harness::<EscForm>::new(300, 160).expect("a GPU adapter");
    let edit = h.app().edit;
    assert!(h.has_focus(edit));
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app().log, [EscMsg::FormEscape]);
}

struct EscMemo {
    memo: Handle<Memo<EscMsg>>,
    log: Vec<EscMsg>,
}

impl Application for EscMemo {
    type Message = EscMsg;

    fn init(ui: &mut Ui<EscMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Esc memo")
            .position(10, 10)
            .size(260, 140);
        let memo = form.add(
            Memo::new("notes")
                .on_key(|event| {
                    (event.pressed && event.key == Key::Escape).then_some(EscMsg::Clear)
                })
                .bounds(8, 8, 180, 80),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .bounds(8, 96, 75, 25)
                .on_click(EscMsg::Cancel),
        );
        Self {
            memo,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: EscMsg, _ui: &mut Ui<EscMsg>) {
        self.log.push(message);
    }
}

/// A Memo's own `on_key` hook sees Esc before the form and the cancel button.
#[test]
fn memo_on_key_handles_esc_before_the_cancel_button() {
    let mut h = Harness::<EscMemo>::new(300, 180).expect("a GPU adapter");
    let memo = h.app().memo;
    assert!(h.has_focus(memo));
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app().log, [EscMsg::Clear]);
}

/// Nobody handling Esc still clicks the cancel button, as before.
#[test]
fn esc_still_clicks_cancel_when_nobody_handles_it() {
    let mut h = harness();
    let name = h.app().name;
    h.focus_widget(name);
    press(&mut h, Key::Escape);
    assert_eq!(h.app().log, [Msg::Cancel]);
}

// --- Esc on every focusable idle widget clicks the dialog's Cancel button ------------------

#[derive(Debug, Clone, PartialEq)]
enum EscCancelMsg {
    Ok,
    Cancel,
}

struct EscCancel {
    log: Vec<EscCancelMsg>,
}

impl Application for EscCancel {
    type Message = EscCancelMsg;

    fn init(ui: &mut Ui<EscCancelMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        Self { log: Vec::new() }
    }

    fn update(&mut self, message: EscCancelMsg, _ui: &mut Ui<EscCancelMsg>) {
        self.log.push(message);
    }
}

fn check_esc_clicks_cancel<W: bevel::Widget<EscCancelMsg>>(
    h: &mut Harness<EscCancel>,
    name: &str,
    widget: W,
) {
    let (form, widget) = {
        let mut form = h
            .ui()
            .form()
            .caption(name)
            .position(0, 0)
            .size(640, 480)
            .border(BorderStyle::Dialog);
        let widget = form.add(widget);
        form.add(
            Button::new("OK")
                .default(true)
                .on_click(EscCancelMsg::Ok)
                .bounds(440, 430, 75, 25),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .on_click(EscCancelMsg::Cancel)
                .bounds(520, 430, 75, 25),
        );
        (form.id(), widget)
    };
    h.render();
    h.focus_widget(widget);
    assert!(h.has_focus(widget), "{name}: the widget can take focus");
    let before = h.app().log.len();
    h.press_key(Key::Escape, Modifiers::NONE);
    let new = &h.app().log[before..];
    assert_eq!(
        new,
        [EscCancelMsg::Cancel],
        "{name}: idle Esc must reach the Cancel button"
    );
    h.ui().close(form);
    h.render();
}

#[derive(Clone, Copy)]
enum EscWidget {
    Button,
    CheckBox,
    RadioButton,
    ComboBoxDropDown,
    ComboBoxDropDownList,
    ListBox,
    ListViewReport,
    ListViewLargeIcon,
    TreeView,
    Grid,
    PropertyGrid,
    DateTimePickerDate,
    DateTimePickerTime,
    MonthCalendar,
    SpinEdit,
    Memo,
    Edit,
    TabControl,
    PageControl,
    TrackBar,
    ScrollBar,
    LinkLabel,
    Canvas,
    DockHost,
    ComponentPalette,
    MenuBarPreview,
    PickList,
}

impl EscWidget {
    fn name(self) -> &'static str {
        match self {
            Self::Button => "Button",
            Self::CheckBox => "CheckBox",
            Self::RadioButton => "RadioButton",
            Self::ComboBoxDropDown => "ComboBox (DropDown)",
            Self::ComboBoxDropDownList => "ComboBox (DropDownList)",
            Self::ListBox => "ListBox",
            Self::ListViewReport => "ListView (Report)",
            Self::ListViewLargeIcon => "ListView (LargeIcon)",
            Self::TreeView => "TreeView",
            Self::Grid => "Grid",
            Self::PropertyGrid => "PropertyGrid",
            Self::DateTimePickerDate => "DateTimePicker (date)",
            Self::DateTimePickerTime => "DateTimePicker (time)",
            Self::MonthCalendar => "MonthCalendar",
            Self::SpinEdit => "SpinEdit",
            Self::Memo => "Memo",
            Self::Edit => "Edit",
            Self::TabControl => "TabControl",
            Self::PageControl => "PageControl",
            Self::TrackBar => "TrackBar",
            Self::ScrollBar => "ScrollBar",
            Self::LinkLabel => "LinkLabel",
            Self::Canvas => "Canvas",
            Self::DockHost => "DockHost",
            Self::ComponentPalette => "ComponentPalette",
            Self::MenuBarPreview => "MenuBarPreview",
            Self::PickList => "PickList",
        }
    }
}

/// Every idle focusable control declines plain Esc, so a dialog with a Cancel button still
/// cancels on Esc.
#[test]
fn esc_clicks_cancel_for_every_focusable_widget_when_idle() {
    let mut h = Harness::<EscCancel>::new(680, 520).expect("a GPU adapter");
    for case in [
        EscWidget::Button,
        EscWidget::CheckBox,
        EscWidget::RadioButton,
        EscWidget::ComboBoxDropDown,
        EscWidget::ComboBoxDropDownList,
        EscWidget::ListBox,
        EscWidget::ListViewReport,
        EscWidget::ListViewLargeIcon,
        EscWidget::TreeView,
        EscWidget::Grid,
        EscWidget::PropertyGrid,
        EscWidget::DateTimePickerDate,
        EscWidget::DateTimePickerTime,
        EscWidget::MonthCalendar,
        EscWidget::SpinEdit,
        EscWidget::Memo,
        EscWidget::Edit,
        EscWidget::TabControl,
        EscWidget::PageControl,
        EscWidget::TrackBar,
        EscWidget::ScrollBar,
        EscWidget::LinkLabel,
        EscWidget::Canvas,
        EscWidget::DockHost,
        EscWidget::ComponentPalette,
        EscWidget::MenuBarPreview,
        EscWidget::PickList,
    ] {
        match case {
            EscWidget::Button => {
                check_esc_clicks_cancel(&mut h, case.name(), Button::new("Target"))
            }
            EscWidget::CheckBox => {
                check_esc_clicks_cancel(&mut h, case.name(), CheckBox::new("Target"))
            }
            EscWidget::RadioButton => {
                check_esc_clicks_cancel(&mut h, case.name(), RadioButton::new("Target"))
            }
            EscWidget::ComboBoxDropDown => check_esc_clicks_cancel(
                &mut h,
                case.name(),
                ComboBox::new()
                    .style(ComboStyle::DropDown)
                    .items(["One", "Two"]),
            ),
            EscWidget::ComboBoxDropDownList => check_esc_clicks_cancel(
                &mut h,
                case.name(),
                ComboBox::new()
                    .style(ComboStyle::DropDownList)
                    .items(["One", "Two"])
                    .selected(0),
            ),
            EscWidget::ListBox => check_esc_clicks_cancel(
                &mut h,
                case.name(),
                ListBox::new().items(["One", "Two"]).selected(0),
            ),
            EscWidget::ListViewReport => check_esc_clicks_cancel(
                &mut h,
                case.name(),
                ListView::new()
                    .column(Column::new("Name").width(120))
                    .items([ListItem::new("One").subitem("1")]),
            ),
            EscWidget::ListViewLargeIcon => check_esc_clicks_cancel(
                &mut h,
                case.name(),
                ListView::new()
                    .style(ListViewStyle::LargeIcon)
                    .items([ListItem::new("One"), ListItem::new("Two")]),
            ),
            EscWidget::TreeView => check_esc_clicks_cancel(
                &mut h,
                case.name(),
                TreeView::new().root(TreeNode::new("Root")),
            ),
            EscWidget::Grid => check_esc_clicks_cancel(
                &mut h,
                case.name(),
                Grid::new()
                    .column(GridColumn::new("Name").width(100))
                    .virtual_cells(2, |_, _| "cell".to_owned()),
            ),
            EscWidget::PropertyGrid => check_esc_clicks_cancel(
                &mut h,
                case.name(),
                PropertyGrid::new().row(PropertyRow::text("Name", "Value")),
            ),
            EscWidget::DateTimePickerDate => check_esc_clicks_cancel(
                &mut h,
                case.name(),
                DateTimePicker::new(DtpStyle::ShortDate),
            ),
            EscWidget::DateTimePickerTime => {
                check_esc_clicks_cancel(&mut h, case.name(), DateTimePicker::new(DtpStyle::Time))
            }
            EscWidget::MonthCalendar => {
                check_esc_clicks_cancel(&mut h, case.name(), MonthCalendar::new())
            }
            EscWidget::SpinEdit => {
                check_esc_clicks_cancel(&mut h, case.name(), SpinEdit::new().value(5))
            }
            EscWidget::Memo => check_esc_clicks_cancel(&mut h, case.name(), Memo::new("text")),
            EscWidget::Edit => check_esc_clicks_cancel(&mut h, case.name(), Edit::new("text")),
            EscWidget::TabControl => {
                check_esc_clicks_cancel(&mut h, case.name(), TabControl::new())
            }
            EscWidget::PageControl => {
                check_esc_clicks_cancel(&mut h, case.name(), PageControl::new())
            }
            EscWidget::TrackBar => {
                check_esc_clicks_cancel(&mut h, case.name(), TrackBar::horizontal())
            }
            EscWidget::ScrollBar => {
                check_esc_clicks_cancel(&mut h, case.name(), ScrollBar::vertical())
            }
            EscWidget::LinkLabel => {
                check_esc_clicks_cancel(&mut h, case.name(), LinkLabel::new("A link"))
            }
            EscWidget::Canvas => {
                check_esc_clicks_cancel(&mut h, case.name(), Canvas::new().focusable(true))
            }
            EscWidget::DockHost => check_esc_clicks_cancel(&mut h, case.name(), DockHost::new()),
            EscWidget::ComponentPalette => check_esc_clicks_cancel(
                &mut h,
                case.name(),
                ComponentPalette::new()
                    .pages([PalettePage::new("Standard").component(PaletteItem::new("Button"))]),
            ),
            EscWidget::MenuBarPreview => {
                let mut preview = MenuBarPreview::<EscCancelMsg>::new();
                preview
                    .set_menu(Menu::new().item(MenuItem::new("&Item").on_click(EscCancelMsg::Ok)));
                preview.set_selection(Some(vec![0]));
                check_esc_clicks_cancel(&mut h, case.name(), preview)
            }
            EscWidget::PickList => check_esc_clicks_cancel(&mut h, case.name(), PickList::new()),
        }
    }
}

/// A SpinEdit consumes Esc only while its edit text differs from the committed value.
#[test]
fn spin_edit_escape_reverts_text_then_falls_through_to_cancel() {
    let mut h = Harness::<EscCancel>::new(680, 520).expect("a GPU adapter");
    let (form, spin) = {
        let mut form = h
            .ui()
            .form()
            .caption("Spin Esc")
            .position(0, 0)
            .size(320, 160)
            .border(BorderStyle::Dialog);
        let spin = form.add(SpinEdit::new().value(5).bounds(8, 8, 121, 21));
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .on_click(EscCancelMsg::Cancel)
                .bounds(8, 80, 75, 25),
        );
        (form.id(), spin)
    };
    h.render();
    h.focus_widget(spin);
    h.type_text("9");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(h.app().log.is_empty(), "reverted text consumes Esc");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(
        h.app().log,
        [EscCancelMsg::Cancel],
        "with nothing to revert Esc clicks Cancel"
    );
    h.ui().close(form);
    h.render();
}

// --- Canvas/Viewport keys beat menu shortcuts and dock handling ----------------------------

#[derive(Debug, Clone, PartialEq)]
enum CanvasKeyMsg {
    Canvas(char),
    Escape,
    MenuCut,
    MenuCopy,
    MenuPaste,
    MenuSave,
    Cancel,
}

struct CanvasDockKeys {
    canvas: Handle<Canvas<CanvasKeyMsg>>,
    log: Vec<CanvasKeyMsg>,
}

impl Application for CanvasDockKeys {
    type Message = CanvasKeyMsg;

    fn init(ui: &mut Ui<CanvasKeyMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let menu = Menu::new().submenu(
            "&Edit",
            Menu::new()
                .item(
                    MenuItem::new("Cu&t")
                        .shortcut(Shortcut::command('x'))
                        .on_click(CanvasKeyMsg::MenuCut),
                )
                .item(
                    MenuItem::new("&Copy")
                        .shortcut(Shortcut::command('c'))
                        .on_click(CanvasKeyMsg::MenuCopy),
                )
                .item(
                    MenuItem::new("&Paste")
                        .shortcut(Shortcut::command('v'))
                        .on_click(CanvasKeyMsg::MenuPaste),
                )
                .item(
                    MenuItem::new("&Save")
                        .shortcut(Shortcut::command('s'))
                        .on_click(CanvasKeyMsg::MenuSave),
                ),
        );
        let mut form = ui
            .form()
            .caption("Canvas keys")
            .position(4, 4)
            .size(360, 260)
            .menu(menu)
            .accelerators_first(true);
        let host = form.add(DockHost::new());
        let (_, canvas) = form.ui().dock_document(
            host,
            DockPanel::new("Map").id("map"),
            Canvas::new()
                .bounds(0, 0, 300, 180)
                .focusable(true)
                .on_key(|event| {
                    if !event.pressed {
                        return None;
                    }
                    let m = event.modifiers;
                    let Key::Char(c) = event.key else {
                        return (event.key == Key::Escape).then_some(CanvasKeyMsg::Escape);
                    };
                    if !m.ctrl
                        && !m.alt
                        && !m.logo
                        && !m.shift
                        && matches!(c, 'b' | 'e' | 'g' | 'i' | 's')
                    {
                        return Some(CanvasKeyMsg::Canvas(c));
                    }
                    if (m.ctrl || m.logo) && !m.alt && matches!(c, 'c' | 'x' | 'v') {
                        return Some(CanvasKeyMsg::Canvas(c));
                    }
                    None
                }),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .bounds(8, 220, 75, 25)
                .on_click(CanvasKeyMsg::Cancel),
        );
        form.ui()[canvas].set_bounds(0, 0, 300, 180);
        Self {
            canvas,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: CanvasKeyMsg, _ui: &mut Ui<CanvasKeyMsg>) {
        self.log.push(message);
    }
}

/// Tool keys, Ctrl+C/X/V and Esc reach a focused Canvas inside a dock instead of being
/// eaten by the dock or the menu bar; a key the canvas declines still reaches the menu.
#[test]
fn canvas_in_a_dock_gets_tool_clipboard_and_escape_keys_before_menus() {
    let mut h = Harness::<CanvasDockKeys>::new(400, 300).expect("a GPU adapter");
    h.render();
    let canvas = h.app().canvas;
    h.focus_widget(canvas);
    assert!(h.has_focus(canvas));

    for c in ['b', 'e', 'g', 'i', 's'] {
        h.press_key(Key::Char(c), Modifiers::NONE);
    }
    let command = command();
    for c in ['c', 'x', 'v'] {
        h.press_key(Key::Char(c), command);
    }
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(
        h.app().log,
        [
            CanvasKeyMsg::Canvas('b'),
            CanvasKeyMsg::Canvas('e'),
            CanvasKeyMsg::Canvas('g'),
            CanvasKeyMsg::Canvas('i'),
            CanvasKeyMsg::Canvas('s'),
            CanvasKeyMsg::Canvas('c'),
            CanvasKeyMsg::Canvas('x'),
            CanvasKeyMsg::Canvas('v'),
            CanvasKeyMsg::Escape,
        ],
        "the focused canvas saw every tool, clipboard and escape key"
    );

    // A key the canvas declines still reaches the menu shortcut.
    h.press_key(Key::Char('s'), command);
    assert_eq!(h.app().log.last(), Some(&CanvasKeyMsg::MenuSave));
    assert!(!h.app().log.contains(&CanvasKeyMsg::Cancel));
}
