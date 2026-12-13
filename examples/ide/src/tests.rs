//! Bevel Studio through the harness: the default frame, the designer's selection and
//! inspector, property editing, the project tree, and the View → Theme menu.

use bevel::{Key, Modifiers, Point, testing::Harness};

use super::{Ide, Msg, ThemeChoice, WINDOW};

fn harness() -> Harness<Ide> {
    Harness::new(WINDOW.0 as u32 + 20, WINDOW.1 as u32 + 20).expect("a GPU adapter")
}

/// The modifier for document start/end shortcuts: Command on macOS, Ctrl elsewhere.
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

/// A point in the design canvas at the centre of component `index`.
fn design_point(h: &Harness<Ide>, index: usize) -> Point {
    let surface = h
        .widget_rect(h.app().surface)
        .expect("the designer is laid out");
    let rect = h.app().components[index].rect();
    Point::new(
        surface.x + rect.x + rect.width / 2,
        surface.y + rect.y + rect.height / 2,
    )
}

#[test]
fn renders_in_every_theme() {
    let mut h = harness();
    let classic = h.render();
    h.assert_snapshot("ide");

    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("ide_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("ide_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
    assert_eq!(classic, h.render(), "Classic comes back pixel for pixel");
}

#[test]
fn clicking_a_control_selects_it_and_fills_the_inspector() {
    let mut h = harness();
    // Button1 is component 1; its design rectangle is known to the app.
    let point = design_point(&h, 1);
    h.click(point);

    let (box_handle, properties, value, value_cell) = (
        h.app().inspector_box,
        h.app().properties,
        h.app().value,
        h.app().value_cell,
    );
    assert_eq!(h.app().selected, 1);
    assert_eq!(h.ui()[box_handle].selection(), Some(1));
    assert_eq!(h.ui()[properties].selection(), Some(0));
    assert_eq!(h.ui()[value].text(), "Button1");
    assert_eq!(h.ui()[value_cell].text(), "Button1");
    assert!(h.ui()[value_cell].is_visible());
    assert_eq!(h.ui()[properties].item(0).text(1), "Button1");
    assert_eq!(h.ui()[properties].item(1).text(1), "&OK");
    h.assert_snapshot("ide_selected");
}

#[test]
fn editing_a_property_updates_the_control_and_the_list() {
    let mut h = harness();
    h.click(design_point(&h, 1));
    // Select the Caption row, clear the edit under the list and type a new value. Clearing
    // through the widget rather than select-all keeps this independent of font metrics and
    // of the keyboard layout's select-all shortcut.
    h.send(Msg::SelectProperty(Some(1)));
    let value = h.app().value;
    h.focus_widget(value);
    h.ui()[value].set_text("");
    h.type_text("&Start");
    assert_eq!(h.app().components[1].caption, "&Start");
    let (properties, value_cell, status) = (h.app().properties, h.app().value_cell, h.app().status);
    assert_eq!(h.ui()[properties].item(1).text(1), "&Start");
    assert_eq!(h.ui()[value_cell].text(), "&Start");
    assert_eq!(h.ui()[status].text(3), Some("Button1.Caption = &Start"));
}

#[test]
fn the_project_tree_switches_code_pages() {
    let mut h = harness();
    let project = h.app().project;
    let cpp = h.ui()[project].find("cpp").expect("the tree has Unit1.cpp");
    h.send(Msg::Project(Some(cpp)));
    let pages = h.app().code_pages;
    assert_eq!(h.ui()[pages].active_page(), 0);
    let header = h.ui()[project]
        .find("header")
        .expect("the tree has Unit1.h");
    h.send(Msg::Project(Some(header)));
    assert_eq!(h.ui()[pages].active_page(), 1);
    let form = h.ui()[project].find("form").expect("the tree has Form1");
    h.send(Msg::Project(Some(form)));
    assert_eq!(h.app().selected, 0);
}

#[test]
fn the_view_menu_switches_themes() {
    let mut h = harness();
    // View's items: Object Inspector, Project Manager, Component Palette, Messages, Toolbars,
    // Theme. Five Downs move the highlight to Theme (separators are skipped), Right opens the
    // submenu, Down picks XP (past Classic) and Enter applies it.
    h.press_key(Key::Char('v'), Modifiers::ALT);
    for _ in 0..5 {
        h.press_key(Key::Down, Modifiers::NONE);
    }
    h.press_key(Key::Right, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(3), Some("Theme: XP, scheme: Luna Blue"));
}

/// Repaints, then checks that gutter 0 starts at the Memo's first visible line and draws one
/// number per visible text line (never past the document).
fn assert_gutter_matches(h: &mut Harness<Ide>, memo: bevel::Handle<bevel::Memo<Msg>>) {
    h.render();
    let first = h.ui()[memo].first_visible_line();
    let visible = h.ui()[memo].visible_lines() as usize;
    let total = h.ui()[memo].lines().count();
    let expected = visible.min(total.saturating_sub(first));
    assert_eq!(
        h.app().gutter_first[0],
        first,
        "gutter starts at the Memo's first visible line"
    );
    assert_eq!(
        h.app().gutter_rows[0],
        expected,
        "one number per visible text line"
    );
}

#[test]
fn the_gutter_matches_the_memo_at_each_scroll_position() {
    let mut h = harness();
    let memo = h.app().code_cpp;
    h.focus_widget(memo);
    assert_gutter_matches(&mut h, memo);
    assert_eq!(h.app().gutter_first[0], 0);

    let rect = h.widget_rect(memo).expect("the editor is laid out");
    h.wheel(Point::new(rect.x + 20, rect.y + 20), -1);
    assert_eq!(h.app().gutter_first[0], 3, "the wheel moved three lines");
    assert_gutter_matches(&mut h, memo);

    h.press_key(Key::Home, command());
    assert_eq!(h.app().gutter_first[0], 0);
    assert_gutter_matches(&mut h, memo);

    h.press_key(Key::PageDown, Modifiers::NONE);
    assert!(
        h.app().gutter_first[0] > 0,
        "PageDown moved the caret past the first page"
    );
    assert_gutter_matches(&mut h, memo);

    h.press_key(Key::End, command());
    let first = h.ui()[memo].first_visible_line();
    let visible = h.ui()[memo].visible_lines() as usize;
    let total = h.ui()[memo].lines().count();
    assert_eq!(
        first,
        total.saturating_sub(visible),
        "Ctrl+End must reveal the last line at the bottom"
    );
    assert_gutter_matches(&mut h, memo);
    h.assert_snapshot("ide_scrolled");
}

#[test]
fn toggling_a_pane_reflows_the_window() {
    let mut h = harness();
    let before = h
        .widget_rect(h.app().surface)
        .expect("the designer is laid out");
    h.send(Msg::TogglePalette);
    h.render();
    let after = h
        .widget_rect(h.app().surface)
        .expect("the designer is still laid out");
    assert_ne!(
        before, after,
        "hiding the palette gives the designer more room"
    );
    h.send(Msg::TogglePalette);
    h.render();
    assert_eq!(
        h.widget_rect(h.app().surface),
        Some(before),
        "showing it restores the layout"
    );
}
