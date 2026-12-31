//! The Setup wizard driven through the harness: the page flow and the skipped Custom page,
//! the licence gate, the feature menu and its space line, the disk-space dialog, the install
//! timer, cancel confirmation, Enter/Esc and the hidden theme accelerator, plus the four
//! required snapshots.

use std::time::Duration;

use bevel::{Key, Modifiers, Point, ScrollBars, testing::Harness};

use super::{FeatureState, Msg, Page, Setup, ThemeChoice};

fn harness() -> Harness<Setup> {
    let mut h = Harness::new(523, 405).expect("a GPU adapter");
    h.send(Msg::Ignore);
    h
}

fn page(h: &Harness<Setup>) -> Page {
    h.app().page
}

fn next_caption(h: &mut Harness<Setup>) -> String {
    let next = h.app().next;
    h.ui()[next].caption().to_owned()
}

fn next_enabled(h: &mut Harness<Setup>) -> bool {
    let next = h.app().next;
    h.ui()[next].is_enabled()
}

fn back_enabled(h: &mut Harness<Setup>) -> bool {
    let back = h.app().back;
    h.ui()[back].is_enabled()
}

fn reach_license(h: &mut Harness<Setup>) {
    h.send(Msg::Next);
    assert_eq!(page(h), Page::License);
}

fn reach_custom(h: &mut Harness<Setup>) {
    reach_license(h);
    let accept = h.app().accept;
    h.click_widget(accept);
    h.send(Msg::Next);
    h.send(Msg::Next);
    let custom = h.app().custom_type;
    h.click_widget(custom);
    h.send(Msg::Next);
    assert_eq!(page(h), Page::Custom);
}

fn reach_ready(h: &mut Harness<Setup>) {
    reach_license(h);
    let accept = h.app().accept;
    h.click_widget(accept);
    h.send(Msg::Next);
    h.send(Msg::Next);
    h.send(Msg::Next);
    assert_eq!(page(h), Page::Ready);
}

fn run_ticks(h: &mut Harness<Setup>, count: usize) {
    for _ in 0..count {
        h.run_timers_after(Duration::from_millis(100));
    }
}

#[test]
fn page_flow_skips_the_custom_page_for_a_typical_setup() {
    let mut h = harness();
    assert_eq!(page(&h), Page::Welcome);
    assert!(!back_enabled(&mut h), "Back is disabled on the first page");
    assert_eq!(next_caption(&mut h), "&Next >");

    reach_license(&mut h);
    assert!(back_enabled(&mut h));
    assert!(!next_enabled(&mut h), "the licence gate holds Next");

    let accept = h.app().accept;
    h.click_widget(accept);
    h.send(Msg::Next);
    assert_eq!(page(&h), Page::Customer);
    let org = h.app().org_edit;
    assert_eq!(h.ui()[org].text(), "Bevel Workshop");
    h.send(Msg::Next);
    assert_eq!(page(&h), Page::SetupType);

    // Typical: Ready comes next, with no Custom Setup stop.
    h.send(Msg::Next);
    assert_eq!(page(&h), Page::Ready);
    assert_eq!(next_caption(&mut h), "&Install");

    // Back returns to Setup Type, and choosing Custom inserts the page.
    h.send(Msg::Back);
    assert_eq!(page(&h), Page::SetupType);
    let custom = h.app().custom_type;
    h.click_widget(custom);
    h.send(Msg::Next);
    assert_eq!(page(&h), Page::Custom);
    h.send(Msg::Next);
    assert_eq!(page(&h), Page::Ready);
    h.send(Msg::Back);
    assert_eq!(page(&h), Page::Custom);
}

#[test]
fn the_licence_gate_needs_an_acceptance() {
    let mut h = harness();
    reach_license(&mut h);
    assert!(!next_enabled(&mut h));
    let memo = h.app().license_memo;
    assert!(h.ui()[memo].is_read_only());
    assert_eq!(h.ui()[memo].scroll_bars_value(), ScrollBars::Vertical);

    // Enter does nothing while Next is disabled.
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(page(&h), Page::License);

    let accept = h.app().accept;
    h.click_widget(accept);
    assert!(h.app().accepted);
    assert!(next_enabled(&mut h));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(page(&h), Page::Customer);

    // Going back and choosing "I do not accept" closes the gate again.
    h.send(Msg::Back);
    assert_eq!(page(&h), Page::License);
    let decline = h.app().decline;
    h.click_widget(decline);
    assert!(!h.app().accepted);
    assert!(!next_enabled(&mut h));
}

#[test]
fn the_feature_menu_changes_the_state_and_the_required_space() {
    let mut h = harness();
    reach_custom(&mut h);

    assert_eq!(h.app().features[0].state, FeatureState::Local);
    assert_eq!(h.app().required_mb(), 19);
    let required = h.app().required_label;
    assert_eq!(
        h.ui()[required].caption(),
        "This feature requires 12MB on your hard drive."
    );

    // The drive button opens the classic menu; N chooses "not available".
    h.send(Msg::FeatureMenu(0));
    assert!(h.ui().has_popup(), "the feature menu opens");
    h.press_key(Key::Char('n'), Modifiers::NONE);
    assert!(!h.ui().has_popup());
    assert_eq!(h.app().features[0].state, FeatureState::Unavailable);
    assert_eq!(h.app().required_mb(), 7);
    assert_eq!(
        h.ui()[required].caption(),
        "This feature will not be installed."
    );
    let total = h.app().total_label;
    assert_eq!(
        h.ui()[total].caption(),
        "Total space required on drive C: 7 MB"
    );

    // The subfeature entry and the local entry restore it.
    h.send(Msg::FeatureMenu(0));
    h.press_key(Key::Char('s'), Modifiers::NONE);
    assert_eq!(h.app().features[0].state, FeatureState::All);
    h.send(Msg::FeatureMenu(0));
    h.press_key(Key::Char('l'), Modifiers::NONE);
    assert_eq!(h.app().features[0].state, FeatureState::Local);
    assert_eq!(h.app().required_mb(), 19);
}

#[test]
fn the_space_dialog_lists_the_drives_and_ok_closes_it() {
    let mut h = harness();
    reach_custom(&mut h);
    h.send(Msg::Space);
    let form = h.app().space_form.expect("the dialog is open");
    assert!(h.form_rect(form).is_some());
    let list = h.app().space_list.expect("the drive list");
    assert_eq!(h.ui()[list].len(), 3);
    assert_eq!(h.ui()[list].columns().len(), 5);
    assert_eq!(h.ui()[list].item(0).text(0), "C:");
    assert_eq!(h.ui()[list].item(0).text(3), "19 MB");
    assert_eq!(h.ui()[list].item(0).text(4), "12.3 GB");

    h.press_key(Key::Enter, Modifiers::NONE);
    h.render();
    assert!(h.app().space_form.is_none());
    assert!(h.form_rect(form).is_none());
}

#[test]
fn the_install_timer_stops_at_the_end() {
    let mut h = harness();
    reach_ready(&mut h);
    h.send(Msg::Next);
    assert_eq!(page(&h), Page::Installing);
    assert!(h.app().timer.is_some());
    assert!(!next_enabled(&mut h), "Next is disabled while installing");

    run_ticks(&mut h, 10);
    assert_eq!(h.app().progress, 40);
    assert_eq!(page(&h), Page::Installing);
    assert!(h.app().timer.is_some());

    run_ticks(&mut h, 20);
    assert_eq!(h.app().progress, 100);
    assert_eq!(page(&h), Page::Finish);
    assert!(h.app().timer.is_none(), "the timer stops when done");
    assert_eq!(next_caption(&mut h), "&Finish");

    // No pending tick can move the bar any more.
    let bar = h.app().bar;
    let position = h.ui()[bar].get_position();
    h.run_timers_after(Duration::from_secs(1));
    assert_eq!(h.ui()[bar].get_position(), position);
    assert_eq!(page(&h), Page::Finish);
}

#[test]
fn cancelling_during_installation_asks_first() {
    let mut h = harness();
    reach_ready(&mut h);
    h.send(Msg::Next);
    assert!(h.app().timer.is_some());

    // No keeps the installation running.
    h.send(Msg::Cancel);
    assert!(h.app().confirm_form.is_some(), "the confirmation opens");
    h.press_key(Key::Char('n'), Modifiers::NONE);
    h.render();
    assert!(h.app().confirm_form.is_none());
    assert!(h.app().timer.is_some());
    assert_eq!(page(&h), Page::Installing);
    let before = h.app().progress;
    run_ticks(&mut h, 1);
    assert_eq!(h.app().progress, before + 4);

    // Yes stops the timer and closes the wizard.
    h.send(Msg::Cancel);
    h.press_key(Key::Char('y'), Modifiers::NONE);
    h.render();
    let main = h.app().main;
    assert!(h.app().timer.is_none());
    assert!(h.app().confirm_form.is_none());
    assert!(h.form_rect(main).is_none(), "the wizard closed");
}

#[test]
fn enter_and_escape_drive_the_default_and_cancel_buttons() {
    let mut h = harness();
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(page(&h), Page::License);
    let accept = h.app().accept;
    h.click_widget(accept);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(page(&h), Page::Customer);

    h.press_key(Key::Escape, Modifiers::NONE);
    h.render();
    let main = h.app().main;
    assert!(h.form_rect(main).is_none(), "Esc cancels the wizard");
}

#[test]
fn the_hidden_accelerator_cycles_the_theme() {
    let mut h = harness();
    reach_license(&mut h);
    let accept = h.app().accept;
    h.click_widget(accept);
    h.send(Msg::Next);
    assert_eq!(page(&h), Page::Customer);
    // The edit has the focus: the form handler still sees the key after the control declines.
    let name = h.app().name_edit;
    h.focus_widget(name);

    assert_eq!(h.app().theme, ThemeChoice::Classic);
    let ctrl_shift = Modifiers {
        ctrl: true,
        shift: true,
        ..Modifiers::NONE
    };
    h.press_key(Key::Char('T'), ctrl_shift);
    assert_eq!(h.app().theme, ThemeChoice::Xp);
    h.press_key(Key::Char('T'), ctrl_shift);
    assert_eq!(h.app().theme, ThemeChoice::Vista);
    h.press_key(Key::Char('T'), ctrl_shift);
    assert_eq!(h.app().theme, ThemeChoice::Classic);
}

#[test]
fn the_destination_folder_dialog_updates_the_path() {
    let mut h = harness();
    reach_custom(&mut h);
    h.send(Msg::ChangeFolder);
    let dialog = h.app().destination.as_ref().expect("the dialog is open");
    let form = dialog.form;
    let list = dialog.list;
    assert!(h.form_rect(form).is_some());

    h.ui()[list].set_selected(Some(1));
    h.send(Msg::DestinationPicked(Some(1)));
    h.send(Msg::DestinationDone(bevel::ModalResult::Ok));
    h.render();
    assert!(h.app().destination.is_none());
    assert_eq!(h.app().install_to, r"C:\Apps\Bevel Setup");
    let edit = h.app().install_edit;
    assert_eq!(h.ui()[edit].text(), r"C:\Apps\Bevel Setup");
}

#[test]
fn the_navigation_row_hits_at_the_snapshot_coordinates() {
    let mut h = harness();
    // The browser spec uses the same desktop points: the window opens at (8, 8).
    h.click(Point::new(379, 370));
    assert_eq!(page(&h), Page::License);
    h.click(Point::new(40, 316));
    assert!(h.app().accepted);
    h.click(Point::new(379, 370));
    assert_eq!(page(&h), Page::Customer);
}

#[test]
fn renders_the_welcome_page_in_every_theme() {
    let mut h = harness();
    h.assert_snapshot("setup_welcome_classic");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("setup_welcome_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("setup_welcome_vista");
}

#[test]
fn the_subfeatures_entry_reaches_a_parent_and_its_children() {
    let mut h = harness();
    reach_custom(&mut h);
    assert_eq!(h.app().features.len(), 6, "Examples has two subfeatures");
    h.send(Msg::FeatureMenu(3));
    h.press_key(Key::Char('s'), Modifiers::NONE);
    for index in 3..6 {
        assert_eq!(h.app().features[index].state, FeatureState::All);
    }
    // Unavailable travels down the same subtree.
    h.send(Msg::FeatureMenu(3));
    h.press_key(Key::Char('n'), Modifiers::NONE);
    for index in 3..6 {
        assert_eq!(h.app().features[index].state, FeatureState::Unavailable);
    }
}

#[test]
fn renders_custom_setup_with_the_feature_menu_open_on_xp() {
    let mut h = harness();
    h.send(Msg::Theme(ThemeChoice::Xp));
    reach_custom(&mut h);
    // The last row's drive button opens the menu below the whole tree, so the snapshot still
    // shows the selected feature and the other rows.
    let button = h.app().feature_buttons[h.app().features.len() - 1];
    let rect = h.widget_rect(button).expect("the drive button is shown");
    h.click(Point::new(rect.x + 8, rect.y + 8));
    assert!(h.ui().has_popup());
    h.assert_snapshot("setup_custom_menu_xp");
}

#[test]
fn renders_installing_at_forty_percent_in_classic() {
    let mut h = harness();
    reach_ready(&mut h);
    h.send(Msg::Next);
    run_ticks(&mut h, 10);
    assert_eq!(h.app().progress, 40);
    h.assert_snapshot("setup_installing_classic");
}

#[test]
fn renders_the_disk_space_dialog_on_vista() {
    let mut h = harness();
    h.send(Msg::Theme(ThemeChoice::Vista));
    reach_custom(&mut h);
    h.send(Msg::Space);
    assert!(h.app().space_form.is_some());
    h.assert_snapshot("setup_disk_space_vista");
}
