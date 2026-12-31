//! The word processor driven through the harness: typing and undo, the format bar and
//! toggles, alignment, ruler drags and tab stops, the Paragraph dialog, Date and Time,
//! toolbar/ruler/status relayouts, Find, and one snapshot per theme plus the two forms and
//! an XP tooltip.

use bevel::{FindAction, Key, Modifiers, Point, testing::Harness};

use super::{Msg, ThemeChoice, WriteApp};
use crate::editor::{Align, Pos, Selection};

fn harness() -> Harness<WriteApp> {
    let mut h = Harness::new(611, 430).expect("a GPU adapter");
    h.send(Msg::Ignore);
    h
}

fn plain(h: &Harness<WriteApp>) -> String {
    h.app().doc.plain()
}

fn selected(h: &Harness<WriteApp>) -> String {
    h.app().doc.selected_text(h.app().sel)
}

fn centre(rect: bevel::Rect) -> Point {
    Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2)
}

fn page_rect(h: &Harness<WriteApp>) -> bevel::Rect {
    h.widget_rect(h.app().page).expect("the page is shown")
}

#[test]
fn typing_and_undo_restore_the_document() {
    let mut h = harness();
    let before = plain(&h);
    let page = h.app().page;
    h.focus_widget(page);
    h.type_text("XYZ");
    assert_eq!(plain(&h), format!("XYZ{before}"));
    h.press_key(
        Key::Char('z'),
        Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(plain(&h), before, "one Undo removes the typed run");
}

#[test]
fn undo_is_disabled_until_there_is_something_to_undo() {
    let mut h = harness();
    let standard = h.app().standard;
    assert!(
        !h.ui()[standard].is_button_enabled(12),
        "nothing to undo yet"
    );
    let page = h.app().page;
    h.focus_widget(page);
    h.type_text("A");
    assert!(
        h.ui()[standard].is_button_enabled(12),
        "typing enables Undo"
    );
    h.press_key(
        Key::Char('z'),
        Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    assert!(!h.ui()[standard].is_button_enabled(12));
}

#[test]
fn bold_toggles_and_the_format_bar_reflects_the_caret() {
    let mut h = harness();
    let page = h.app().page;
    h.focus_widget(page);
    h.press_key(
        Key::Char('a'),
        Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    let toggles = h.app().toggles;
    let rects = h
        .toolbar_button_rects(toggles)
        .expect("the format buttons are laid out");
    // The heading starts bold, so the first click clears it for the whole selection and
    // the second puts it back; the button follows the document both times.
    assert!(
        h.ui()[toggles].is_down(0),
        "the bold heading shows in the bar"
    );
    h.click(centre(rects[0]));
    assert!(!h.ui()[toggles].is_down(0), "Bold is released");
    assert!(!h.app().doc.style_at(Pos::new(0, 0)).bold);
    h.click(centre(rects[0]));
    assert!(h.ui()[toggles].is_down(0), "Bold is pressed");
    assert!(h.app().doc.style_at(Pos::new(0, 0)).bold);
}

#[test]
fn alignment_shortcuts_and_the_radio_buttons_agree() {
    let mut h = harness();
    let page = h.app().page;
    h.focus_widget(page);
    h.press_key(
        Key::Char('e'),
        Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(h.app().doc.paras[0].align, Align::Center);
    let alignment = h.app().alignment;
    assert!(h.ui()[alignment].is_down(1));
    h.press_key(
        Key::Char('l'),
        Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(h.app().doc.paras[0].align, Align::Left);
    assert!(h.ui()[alignment].is_down(0));
}

#[test]
fn dragging_the_ruler_changes_the_paragraph_indent() {
    let mut h = harness();
    let ruler = h.app().ruler;
    let rect = h.widget_rect(ruler).expect("the ruler is shown");
    let origin = rect.x + crate::editor::PAGE_BORDER + crate::editor::MARGIN;
    let y = rect.y + 15;
    assert_eq!(h.app().doc.paras[0].left, 0);
    h.drag(Point::new(origin, y), Point::new(origin + 48, y));
    assert_eq!(
        h.app().doc.paras[0].left,
        48,
        "the left marker moved half an inch"
    );
}

#[test]
fn clicking_the_ruler_adds_a_tab_stop() {
    let mut h = harness();
    let ruler = h.app().ruler;
    let rect = h.widget_rect(ruler).expect("the ruler is shown");
    let origin = rect.x + crate::editor::PAGE_BORDER + crate::editor::MARGIN;
    h.click(Point::new(origin + 192, rect.y + 10));
    assert_eq!(h.app().doc.paras[0].tabs, vec![192]);
}

#[test]
fn the_paragraph_dialog_applies_indents_and_alignment() {
    let mut h = harness();
    h.send(Msg::ShowParagraph);
    let dialog = h.app().paragraph.as_ref().expect("the dialog is open");
    let (left, rig, first) = (dialog.left, dialog.right, dialog.first);
    let right_radio = dialog.alignment[2];
    let ok = dialog.ok;
    h.ui()[left].set_text("0.50");
    h.ui()[rig].set_text("0.25");
    h.ui()[first].set_text("0.25");
    h.click_widget(right_radio);
    h.click_widget(ok);
    let paragraph = &h.app().doc.paras[0];
    assert_eq!(paragraph.left, 48);
    assert_eq!(paragraph.right, 24);
    assert_eq!(paragraph.first, 24);
    assert_eq!(paragraph.align, Align::Right);
    assert!(h.app().paragraph.is_none(), "OK closes the form");
}

#[test]
fn date_and_time_uses_the_fixed_clock() {
    let mut h = harness();
    let page = h.app().page;
    h.focus_widget(page);
    h.press_key(
        Key::End,
        Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    h.send(Msg::ShowDate);
    let ok = h.app().date.as_ref().expect("the dialog is open").ok;
    h.click_widget(ok);
    assert!(
        plain(&h).ends_with("14 December 2026"),
        "the first format is inserted: {}",
        plain(&h)
    );
}

#[test]
fn view_toggles_relayout_the_page() {
    let mut h = harness();
    let before = page_rect(&h);
    h.send(Msg::ToggleToolbar);
    let after = page_rect(&h);
    assert_eq!(
        after.y,
        before.y - 30,
        "the toolbar row and its etched edge disappear"
    );
    assert_eq!(after.height, before.height + 30);
    h.send(Msg::ToggleToolbar);
    assert_eq!(page_rect(&h), before);

    h.send(Msg::ToggleRuler);
    let without = page_rect(&h);
    assert_eq!(without.y, before.y - (crate::editor::RULER_HEIGHT + 7));
    h.send(Msg::ToggleRuler);
    h.send(Msg::ToggleStatus);
    let without = page_rect(&h);
    assert_eq!(
        without.height,
        before.height + 20,
        "the status bar row is gone"
    );
}

#[test]
fn find_selects_the_match_and_f3_moves_on() {
    let mut h = harness();
    h.send(Msg::ShowFind);
    h.type_text("bevel");
    if let Some(button) = h.find::<bevel::Button<Msg>>("Find Next") {
        h.click_widget(button);
    } else {
        h.press_key(Key::Enter, Modifiers::NONE);
    }
    assert_eq!(selected(&h).to_lowercase(), "bevel");
    let first = h.app().sel;
    // Find Next is also on F3 from the document; close the modeless dialog first, as a
    // user does when returning to the text.
    h.send(Msg::Find(FindAction::Close));
    let page = h.app().page;
    h.focus_widget(page);
    h.press_key(Key::F(3), Modifiers::NONE);
    assert_ne!(h.app().sel, first, "F3 finds the next occurrence");
    assert_eq!(selected(&h).to_lowercase(), "bevel");
}

#[test]
fn renders_in_every_theme_and_the_dialogs() {
    let mut h = harness();
    h.assert_snapshot("writepad_classic");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("writepad_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("writepad_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));

    h.send(Msg::ShowFont);
    assert!(h.find::<bevel::FontDialog<Msg>>("Font").is_some());
    h.assert_snapshot("writepad_font_classic");
    if let Some(form) = h.app().font_form {
        h.ui().close(form);
    }
    h.send(Msg::Ignore);
    h.send(Msg::ShowParagraph);
    h.assert_snapshot("writepad_paragraph_classic");
}

#[test]
fn an_xp_toolbar_tooltip_is_drawn() {
    use std::time::Duration;

    let mut h = harness();
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.ui().set_tooltip_options(
        bevel::TooltipOptions::default()
            .initial(Duration::ZERO)
            .reshow(Duration::ZERO)
            .autopop(Duration::ZERO)
            .max_width(0),
    );
    let standard = h.app().standard;
    let rects = h
        .toolbar_button_rects(standard)
        .expect("the toolbar is laid out");
    h.pointer_move(centre(rects[2]));
    h.run_timers_after(Duration::from_millis(1));
    assert_eq!(h.ui().tooltip_text(), Some("Save"));
    h.assert_snapshot("writepad_xp_tooltip");
}

#[test]
fn the_sample_document_is_original_and_mixed() {
    let h = harness();
    let doc = &h.app().doc;
    assert!(doc.paras.len() >= 8);
    assert!(
        doc.paras
            .iter()
            .any(|p| p.bullet != crate::editor::Bullet::None)
    );
    assert!(doc.paras.iter().any(|p| p.align == Align::Center));
    let mut styles = Vec::new();
    for (p, paragraph) in doc.paras.iter().enumerate() {
        for c in 0..paragraph.len() {
            styles.push(doc.style_at(Pos::new(p, c)).face);
        }
    }
    assert!(styles.contains(&crate::editor::FACE_CAPTION));
    assert!(styles.contains(&crate::editor::FACE_MONO));
    assert!(plain(&h).contains("Bevel Write"));
    let _ = Selection::caret(Pos::new(0, 0));
}

#[test]
fn ctrl_shift_t_cycles_the_theme_even_from_the_page() {
    let mut h = harness();
    let page = h.app().page;
    h.focus_widget(page);
    h.press_key(
        Key::Char('T'),
        Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(h.app().theme, ThemeChoice::Xp);
    h.press_key(
        Key::Char('T'),
        Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(h.app().theme, ThemeChoice::Vista);
}
