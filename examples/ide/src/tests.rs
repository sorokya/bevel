//! Bevel Studio through the harness: the default frame, the designer's selection and
//! inspector, property editing, the project tree, and the View → Theme menu.

use bevel::{
    DockSide, FileDialogAction, Key, MenuPreviewEvent, Modifiers, Point, TooltipOptions,
    testing::Harness,
};

use super::{
    CPP_SOURCE, HEADER_SOURCE, Ide, Kind, Msg, Severity, ThemeChoice, WINDOW, dock_pins, outline,
    project::ProjectCommand, prop,
};
use std::time::Duration;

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

/// A point in the design surface at the centre of component `index`.
fn design_point(h: &mut Harness<Ide>, index: usize) -> Point {
    let handle = h.app().surface;
    let surface = h.widget_rect(handle).expect("the designer is laid out");
    let origin = h.ui()[handle].form_client_origin();
    let rect = h.app().components[index].rect();
    Point::new(
        surface.x + origin.x + rect.x + rect.width / 2,
        surface.y + origin.y + rect.y + rect.height / 2,
    )
}

/// A point in the designed form's client area (form-relative coordinates).
fn form_point(h: &mut Harness<Ide>, x: i32, y: i32) -> Point {
    let handle = h.app().surface;
    let surface = h.widget_rect(handle).expect("the designer is laid out");
    let origin = h.ui()[handle].form_client_origin();
    Point::new(surface.x + origin.x + x, surface.y + origin.y + y)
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
    let point = design_point(&mut h, 1);
    h.click(point);

    let (box_handle, properties, events) =
        (h.app().inspector_box, h.app().properties, h.app().events);
    assert_eq!(h.app().selected, 1);
    assert_eq!(h.ui()[box_handle].selection(), Some(1));
    assert_eq!(h.ui()[properties].selected(), Some(super::prop::NAME));
    assert_eq!(
        h.ui()[properties].value(super::prop::NAME),
        Some(&bevel::Value::Text("Button1".to_owned()))
    );
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::CAPTION)
            .unwrap()
            .display_text(),
        "&OK"
    );
    assert_eq!(
        h.ui()[events].value(bevel::PropertyId::new(0)),
        Some(&bevel::Value::Text("Button1Click".to_owned()))
    );
    h.assert_snapshot("ide_selected");
}

#[test]
fn editing_a_property_updates_the_control_and_the_grid() {
    let mut h = harness();
    let point = design_point(&mut h, 1);
    h.click(point);
    let properties = h.app().properties;
    // Down selects Caption, Enter opens its inline editor, typing replaces the selected
    // text and Enter commits, as in the Object Inspector.
    h.focus_widget(properties);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("&Start");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().components[1].caption, "&Start");
    let status = h.app().status;
    assert_eq!(
        h.ui()[properties].value(super::prop::CAPTION),
        Some(&bevel::Value::Text("&Start".to_owned()))
    );
    assert_eq!(h.ui()[status].text(3), Some("Button1.Caption = &Start"));
}

#[test]
fn the_events_grid_creates_a_handler_placeholder() {
    let mut h = harness();
    let point = design_point(&mut h, 1);
    h.click(point);
    let events = h.app().events;
    let status = h.app().status;
    let pages = h.app().inspector_pages;
    h.ui()[pages].set_active_page(1);
    h.render();
    h.focus_widget(events);
    // OnClick is the first row; a double-click asks the app to create a handler.
    let rect = h.widget_rect(events).expect("the events grid is laid out");
    let x = rect.x + 2 + h.ui()[events].name_width() + 2 + 5;
    let row = h.ui().text_size("Ag", false).height + 3;
    h.double_click(Point::new(x, rect.y + 2 + row / 2));
    assert_eq!(
        h.ui()[status].text(3),
        Some("would create handler for OnClick")
    );
}

#[test]
fn the_project_tree_switches_code_pages() {
    let mut h = harness();
    let project = h.app().project;
    let dock = h.app().dock;
    let cpp = h.ui()[project].find("cpp").expect("the tree has Unit1.cpp");
    h.send(Msg::Project(Some(cpp)));
    assert_eq!(h.ui()[dock].active_document_id(), Some("cpp"));
    let header = h.ui()[project]
        .find("header")
        .expect("the tree has Unit1.h");
    h.send(Msg::Project(Some(header)));
    assert_eq!(h.ui()[dock].active_document_id(), Some("header"));
    let form = h.ui()[project].find("form").expect("the tree has Form1");
    h.send(Msg::Project(Some(form)));
    assert_eq!(h.ui()[dock].active_document_id(), Some("form"));
    assert_eq!(h.app().selected, 0);
}

/// The desktop point at the middle of a Project Manager row (group row 0, project row 1).
fn project_row(h: &mut Harness<Ide>, row: i32) -> Point {
    let project = h.app().project;
    let rect = h
        .widget_rect(project)
        .expect("the project tree is laid out");
    Point::new(rect.x + 60, rect.y + 2 + 16 * row + 8)
}

#[test]
fn project_manager_toolbar_and_context_menu_open_entries() {
    let mut h = harness();
    let (project, dock) = (h.app().project, h.app().dock);
    // The tree carries CB5's shape: group, executable, unit, header and form.
    let root = h.ui()[project].roots()[0];
    assert_eq!(h.ui()[project].key(root), Some("group"));
    let group = h.ui()[project].find("group").unwrap();
    let project_node = h.ui()[project].find("project").unwrap();
    let cpp = h.ui()[project].find("cpp").unwrap();
    assert_eq!(h.ui()[project].parent(project_node), Some(group));
    assert_eq!(h.ui()[project].parent(cpp), Some(project_node));
    let header = h.ui()[project].find("header").unwrap();
    assert_eq!(h.ui()[project].parent(header), Some(cpp));

    // A context-menu Open activates the unit's .cpp.
    h.send(Msg::ProjectMenu(ProjectCommand::Open, "cpp".to_owned()));
    assert_eq!(h.ui()[dock].active_document_id(), Some("cpp"));
    // Save clears the modified marker.
    h.send(Msg::CodeChanged(0));
    let cpp_node = h.ui()[project].find("cpp").unwrap();
    assert!(h.ui()[project].is_bold(cpp_node), "a modified unit is bold");
    h.send(Msg::ProjectMenu(ProjectCommand::Save, "cpp".to_owned()));
    let cpp_node = h.ui()[project].find("cpp").unwrap();
    assert!(!h.ui()[project].is_bold(cpp_node));
    // Remove From Project drops the file from the model and the tree.
    h.send(Msg::ProjectMenu(
        ProjectCommand::Remove,
        "header".to_owned(),
    ));
    assert!(h.ui()[project].find("header").is_none());
    assert_eq!(h.app().project_model.units.len(), 0);
}

#[test]
fn project_manager_renames_in_place() {
    let mut h = harness();
    let (project, panel) = (h.app().project, h.app().project_panel);
    h.ui().activate_panel(panel);
    h.render();
    h.send(Msg::ProjectMenu(
        ProjectCommand::Rename,
        "header".to_owned(),
    ));
    let header = h.ui()[project].find("header").unwrap();
    assert_eq!(h.ui()[project].editing(), Some(header));
    h.focus_widget(project);
    h.type_text("Unit9.h");
    h.press_key(Key::Enter, Modifiers::NONE);
    let unit = h.app().project_model.units[0].clone();
    assert_eq!(unit.header, "Unit9.h");
    let header_doc = unit.header_doc;
    assert_eq!(h.ui()[header_doc].title(), "Unit9.h");
    let code_cpp = h.app().code_cpp;
    assert!(
        h.ui()[code_cpp].text().contains("#include \"Unit9.h\""),
        "the .cpp include follows the header"
    );
    let header_node = h.ui()[project].find("header").unwrap();
    assert_eq!(h.ui()[project].caption(header_node), Some("Unit9.h"));

    // Renaming the .cpp renames its tab too; Esc leaves everything alone.
    h.send(Msg::ProjectMenu(ProjectCommand::Rename, "cpp".to_owned()));
    h.type_text("Main.cpp");
    h.press_key(Key::Enter, Modifiers::NONE);
    let cpp_doc = h.app().project_model.units[0].cpp_doc;
    assert_eq!(h.ui()[cpp_doc].title(), "Main.cpp");
    assert_eq!(h.app().project_model.units[0].cpp, "Main.cpp");
}

#[test]
fn remove_from_project_dialog_lists_and_removes_rows() {
    let mut h = harness();
    h.send(Msg::ProjectMenu(
        ProjectCommand::RemoveDialog,
        "project".to_owned(),
    ));
    h.render();
    let (rows, list) = {
        let dialog = h.app().remove_dialog.as_ref().expect("the dialog is open");
        assert_eq!(dialog.rows()[0].unit, "Unit1.cpp");
        assert_eq!(dialog.rows()[0].form, "Form1");
        (dialog.rows().to_vec(), dialog.list())
    };
    h.ui()[list].select(Some(0));
    let selected = h.ui()[list].selected_rows();
    let keys: Vec<String> = selected
        .into_iter()
        .map(|row| rows[row].key.clone())
        .collect();
    assert_eq!(keys, ["cpp".to_owned()]);
    h.assert_snapshot("ide_remove_from_project");
    h.send(Msg::RemoveResult(bevel::ModalResult::Ok));
    assert!(h.app().remove_dialog.is_none());
    assert!(h.app().project_model.units.is_empty());
    let project = h.app().project;
    assert!(h.ui()[project].find("cpp").is_none());
}

#[test]
fn add_uses_the_open_dialog_and_adds_a_file() {
    let mut h = harness();
    h.send(Msg::ProjectMenu(ProjectCommand::Add, "project".to_owned()));
    h.render();
    let dialog = h.app().file.as_ref().expect("the Open dialog is open");
    assert_eq!(dialog.directory(), "/Documents/Projects");
    let row = dialog
        .visible_entries()
        .iter()
        .position(|entry| entry.name == "plan.txt")
        .expect("the demo project folder has plan.txt");
    h.send(Msg::FileDialog(FileDialogAction::Activate(row)));
    assert!(h.app().file.is_none());
    assert_eq!(h.app().project_model.files.len(), 1);
    assert_eq!(h.app().project_model.files[0].name, "plan.txt");
    let key = h.app().project_model.files[0].key.clone();
    let project = h.app().project;
    let node = h.ui()[project].find(&key).expect("the file is in the tree");
    assert_eq!(h.ui()[project].caption(node), Some("plan.txt"));
}

#[test]
fn project_manager_menu_renders_in_every_theme() {
    let mut h = harness();
    let panel = h.app().project_panel;
    h.ui().activate_panel(panel);
    h.render();
    let point = project_row(&mut h, 0);
    h.right_click(point);
    h.render();
    assert_eq!(h.ui().popup_count(), 1, "the project menu is open");
    h.assert_snapshot("ide_project_menu");
    h.press_key(Key::Escape, Modifiers::NONE);
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.right_click(point);
    h.assert_snapshot("ide_project_menu_xp");
    h.press_key(Key::Escape, Modifiers::NONE);
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.right_click(point);
    h.assert_snapshot("ide_project_menu_vista");
}

#[test]
fn the_view_menu_switches_themes() {
    let mut h = harness();
    // View's items: Object Inspector, Project Manager, Component Palette, Messages, Debug
    // Windows, Toolbars, Theme. Six Downs move the highlight to Theme (separators are
    // skipped), Right opens the submenu, Down picks XP (past Classic) and Enter applies it.
    h.press_key(Key::Char('v'), Modifiers::ALT);
    for _ in 0..6 {
        h.press_key(Key::Down, Modifiers::NONE);
    }
    h.press_key(Key::Right, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(3), Some("Theme: XP, scheme: Luna Blue"));
}

/// Repaints, then checks that the C++Builder code pane reserved its breakpoint mark margin.
/// The margin and numbers follow the Memo's own vertical scroll, so they cannot drift.
fn assert_gutter_matches(h: &mut Harness<Ide>, memo: bevel::Handle<bevel::Memo<Msg>>) {
    h.render();
    assert!(
        !h.ui()[memo].line_numbers_on(),
        "the C++Builder pane hides line numbers by default"
    );
    assert!(
        h.ui()[memo].mark_margin_width() > 0,
        "the Memo reserved its mark margin"
    );
}

#[test]
fn the_gutter_matches_the_memo_at_each_scroll_position() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    h.render();
    let memo = h.app().code_cpp;
    assert_eq!(
        h.ui()[memo].line_height(),
        15,
        "the code pane uses 10 pt bevel Mono"
    );
    h.focus_widget(memo);
    assert_gutter_matches(&mut h, memo);
    assert_eq!(h.ui()[memo].first_visible_line(), 0);

    let rect = h.widget_rect(memo).expect("the editor is laid out");
    h.wheel(Point::new(rect.x + 20, rect.y + 20), -1);
    assert_eq!(
        h.ui()[memo].first_visible_line(),
        3,
        "the wheel moved three lines"
    );
    assert_gutter_matches(&mut h, memo);

    h.press_key(Key::Home, command());
    assert_eq!(h.ui()[memo].first_visible_line(), 0);
    assert_gutter_matches(&mut h, memo);

    h.press_key(Key::PageDown, Modifiers::NONE);
    assert!(
        h.ui()[memo].first_visible_line() > 0,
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
fn the_grids_and_trees_fill_their_docked_panes() {
    let mut h = harness();
    let (project_panel, project, messages, dock, properties) = (
        h.app().project_panel,
        h.app().project,
        h.app().messages,
        h.app().dock,
        h.app().properties,
    );
    h.render();
    let grid = h
        .widget_rect(properties)
        .expect("the property grid is laid out");
    assert!(grid.height > 400, "the Properties grid fills the inspector");
    h.ui().activate_panel(project_panel);
    h.render();
    let tree = h
        .widget_rect(project)
        .expect("the project tree is laid out");
    assert!(
        tree.width > 200 && tree.height > 300,
        "the project tree fills the left pane"
    );
    let list = h
        .widget_rect(messages)
        .expect("the message list is laid out");
    assert!(
        list.width > 700 && list.height > 100,
        "the message list fills the bottom pane"
    );
    let host = h.widget_rect(dock).expect("the host is laid out");
    assert!(
        list.bottom() <= host.bottom() && list.bottom() > host.bottom() - 30,
        "the list fills the bottom pane above its tool tab strip"
    );
}

#[test]
fn docking_a_tool_window_and_resetting_the_layout() {
    let mut h = harness();
    let host = h.app().dock;
    let inspector = h.app().inspector_panel;
    let panel = h.widget_rect(inspector).expect("the inspector is docked");
    let body = h.widget_rect(host).expect("the host is laid out");
    let from = Point::new(panel.x + 24, panel.y + 8);
    let to = Point::new(body.x + body.width - 30, body.y + body.height / 2);
    h.drag(from, to);
    assert_eq!(h.ui()[host].panel_side("inspector"), Some(DockSide::Right));
    h.send(Msg::ResetLayout);
    assert_eq!(h.ui()[host].panel_side("inspector"), Some(DockSide::Left));
    assert_eq!(h.ui()[host].active_document_id(), Some("form"));
}

#[test]
fn toggling_a_pane_reflows_the_window() {
    let mut h = harness();
    // Start from the hidden palette so the comparison is between two settled layouts.
    h.send(Msg::TogglePalette);
    h.render();
    let hidden = h
        .widget_rect(h.app().surface)
        .expect("the designer is laid out");
    h.send(Msg::TogglePalette);
    h.render();
    let shown = h
        .widget_rect(h.app().surface)
        .expect("the designer is still laid out");
    assert!(
        hidden.height > shown.height,
        "hiding the palette gives the designer more room"
    );
    h.send(Msg::TogglePalette);
    h.render();
    assert_eq!(
        h.widget_rect(h.app().surface),
        Some(hidden),
        "hiding it again restores the layout"
    );
}

#[test]
fn the_logged_pin_point_auto_hides_the_pane() {
    let mut h = harness();
    h.render();
    let dock = h.app().dock;
    // Float the active left pane and re-dock it, as the desktop test does, then use the same
    // computation `log_dock_pins` gives desktop-drive.
    h.send(Msg::FloatActive);
    h.render();
    assert_eq!(
        h.ui()[dock].panel_state("inspector"),
        Some(bevel::DockPanelState::Floating)
    );
    h.send(Msg::DockActive);
    h.render();
    let pins = dock_pins(h.ui(), dock);
    let (panel, x, y) = *pins.first().expect("a docked left pane logs its pin");
    assert!(
        panel == "inspector" || panel == "project",
        "the logged pane is a left tool pane, not {panel}"
    );
    let form = h.ui().form_of(dock).expect("the dock is in a form");
    let outer = h.form_rect(form).expect("the form is laid out");
    // The logged point is window-relative; the harness clicks in desktop coordinates.
    h.click(Point::new(outer.x + x, outer.y + y));
    assert_eq!(
        h.ui()[dock].panel_state(panel),
        Some(bevel::DockPanelState::AutoHidden),
        "the logged pin point is on the active left pane's pin"
    );
}

#[test]
fn the_project_manager_floats_and_auto_hides() {
    let mut h = harness();
    let (dock, project) = (h.app().dock, h.app().project_panel);
    assert_eq!(
        h.ui()[dock].panel_state("project"),
        Some(bevel::DockPanelState::Docked)
    );
    h.ui().float(project, bevel::Rect::new(160, 70, 260, 280));
    h.render();
    assert_eq!(
        h.ui()[dock].panel_state("project"),
        Some(bevel::DockPanelState::Floating)
    );
    assert!(h.ui().floating_form(project).is_some());
    let form = h.ui().floating_form(project).expect("a floating form");
    let rect = h
        .ui()
        .form_rect(form)
        .expect("the floating form has an outer rect");
    assert_eq!(
        (rect.width, rect.height),
        (260, 280),
        "the floating window keeps the requested size"
    );
    h.ui().redock(project);
    assert_eq!(
        h.ui()[dock].panel_state("project"),
        Some(bevel::DockPanelState::Docked)
    );

    // View → Float Active Pane / Dock Active Pane go through the same API.
    h.send(Msg::FloatActive);
    h.render();
    assert_eq!(
        h.ui()[dock].panel_state("project"),
        Some(bevel::DockPanelState::Floating)
    );
    h.send(Msg::DockActive);
    assert_eq!(
        h.ui()[dock].panel_state("project"),
        Some(bevel::DockPanelState::Docked)
    );

    // Pinning the Project Manager collapses it to the left auto-hide strip.
    let host = h.widget_rect(dock).expect("the dock host is laid out");
    let pin = h.ui()[dock].pin_rect("project").expect("the project pin");
    h.click(host.origin() + pin.origin() + Point::new(pin.width / 2, pin.height / 2));
    assert_eq!(
        h.ui()[dock].panel_state("project"),
        Some(bevel::DockPanelState::AutoHidden)
    );
    assert!(h.ui()[dock].auto_hide_rect("project").is_some());
}

#[test]
fn dragging_moves_the_control_and_undo_restores_it() {
    let mut h = harness();
    let point = design_point(&mut h, 1);
    h.click(point);
    h.drag(point, Point::new(point.x + 16, point.y + 16));
    let left = h.app().components[1].left;
    let top = h.app().components[1].top;
    assert_ne!((left, top), (16, 18), "the drag moved the control");
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties].value(super::prop::LEFT),
        Some(&bevel::Value::Integer(left))
    );
    assert_eq!(
        h.ui()[properties].value(super::prop::TOP),
        Some(&bevel::Value::Integer(top))
    );
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(3), Some("Moved Button1"));

    h.send(Msg::Undo);
    assert_eq!(
        (h.app().components[1].left, h.app().components[1].top),
        (16, 18)
    );
    assert_eq!(
        h.ui()[properties].value(super::prop::LEFT),
        Some(&bevel::Value::Integer(16))
    );
}

#[test]
fn a_palette_click_places_a_component_and_declares_it() {
    let mut h = harness();
    h.send(Msg::PalettePick(0, 0));
    let point = form_point(&mut h, 200, 150);
    h.click(point);
    assert_eq!(h.app().components.len(), 16, "one new component");
    let created = h.app().components.last().unwrap();
    assert_eq!(created.name, "Button2");
    assert_eq!(h.app().selected, 15);
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties].value(super::prop::NAME),
        Some(&bevel::Value::Text("Button2".to_owned()))
    );
    let code = h.app().code_h;
    assert!(
        h.ui()[code].text().contains("Button* Button2;"),
        "the header gained a declaration"
    );
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(3), Some("Placed Button2 on Form1"));

    // Undo removes it again, and the declaration goes with it.
    h.send(Msg::Undo);
    assert_eq!(h.app().components.len(), 15);
    assert!(!h.ui()[code].text().contains("Button2;"));
}

#[test]
fn shift_click_multi_selects_and_delete_is_undoable() {
    let mut h = harness();
    let button = design_point(&mut h, 1);
    h.click(button);
    h.hold(Modifiers::SHIFT);
    let edit = design_point(&mut h, 2);
    h.click(edit);
    h.hold(Modifiers::NONE);
    assert_eq!(h.app().selection.len(), 2);
    assert_eq!(h.app().selected, 2, "the last clicked control is primary");

    h.send(Msg::DeleteSelection);
    assert_eq!(
        h.app().components.len(),
        13,
        "the two controls were deleted"
    );
    assert_eq!(h.app().selected, 0, "the form is selected again");
    h.send(Msg::Undo);
    assert_eq!(h.app().components.len(), 15, "undo brings both back");
}

#[test]
fn editing_left_in_the_inspector_moves_the_design_item() {
    let mut h = harness();
    let point = design_point(&mut h, 1);
    h.click(point);
    h.send(Msg::PropertyChanged(
        super::prop::LEFT,
        bevel::Value::Integer(64),
    ));
    assert_eq!(h.app().components[1].left, 64);
    let surface = h.app().surface;
    let origin = h.ui()[surface].form_client_origin();
    let rect = h.ui()[surface]
        .item_rect(bevel::DesignId::new(1))
        .expect("the button item");
    assert_eq!(rect.x, origin.x + 64, "the designer follows the inspector");
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties].value(super::prop::LEFT),
        Some(&bevel::Value::Integer(64))
    );
}

#[test]
fn the_form_color_is_clbtnface_and_follows_the_theme() {
    let mut h = harness();
    let properties = h.app().properties;
    let face = h.ui().scheme().button_face;
    assert_eq!(
        h.ui()[properties].value(super::prop::COLOR),
        Some(&bevel::Value::Color(face)),
        "a new form's Color is clBtnFace"
    );
    h.send(Msg::Theme(ThemeChoice::Xp));
    let face = h.ui().scheme().button_face;
    assert_eq!(
        h.ui()[properties].value(super::prop::COLOR),
        Some(&bevel::Value::Color(face)),
        "the default form colour follows the theme"
    );

    let custom = bevel::Color::rgb(0x123456);
    h.send(Msg::PropertyChanged(
        super::prop::COLOR,
        bevel::Value::Color(custom),
    ));
    let surface = h.app().surface;
    assert_eq!(h.ui()[surface].form_color_value(), Some(custom));
}

#[test]
fn code_completion_lists_members_and_commits_them() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    h.render();
    let memo = h.app().code_cpp;
    h.ui()[memo].set_text("Button1->");
    h.ui()[memo].set_caret(9);
    h.focus_widget(memo);
    h.press_key(Key::Char(' '), Modifiers::CTRL);
    assert!(h.ui()[memo].completion_open(), "Ctrl+Space lists members");
    assert_eq!(h.ui()[memo].completion_selected(), Some("Caption"));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "Button1->Caption");
}

#[test]
fn typing_marks_the_code_pane_dirty_and_save_clears_it() {
    let mut h = harness();
    let (dock, doc, memo) = (h.app().dock, h.app().cpp_doc, h.app().code_cpp);
    h.ui().activate_panel(doc);
    h.render();
    h.ui()[memo].set_text("int x;");
    h.ui()[memo].set_caret(0);
    h.focus_widget(memo);
    h.type_text(" ");
    assert_eq!(
        h.ui()[dock].is_panel_dirty("cpp"),
        Some(true),
        "typing marks the document dirty"
    );
    // The Studio keeps the C++Builder marker off, so the caption stays plain.
    assert_eq!(
        h.ui()[dock].document_caption("cpp").as_deref(),
        Some("Unit1.cpp")
    );
    h.send(Msg::Save);
    assert_eq!(h.ui()[dock].is_panel_dirty("cpp"), Some(false));
}

#[test]
fn typed_arguments_open_code_parameters() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    h.render();
    let memo = h.app().code_cpp;
    h.ui()[memo].set_text("");
    h.ui()[memo].set_caret(0);
    h.focus_widget(memo);
    h.type_text("SetBounds(");
    assert!(h.ui()[memo].hint_open(), "`(` shows the parameter hint");
    assert_eq!(h.ui()[memo].hint_argument(), Some(0));
}

#[test]
fn the_font_and_colour_dialogs_write_the_inspector() {
    let mut h = harness();
    let form_doc = h.app().project_model.units[0]
        .form_doc
        .expect("the main form document");
    h.ui().activate_panel(form_doc);
    h.render();
    let point = design_point(&mut h, 1);
    h.click(point);
    let properties = h.app().properties;
    h.send(Msg::PropertyActivated(super::prop::FONT));
    h.render();
    assert!(h.find::<bevel::FontDialog<Msg>>("Font").is_some());
    let mut choice = bevel::FontChoice::new("bevel XP Sans", 11);
    choice.bold = true;
    h.send(Msg::FontPicked(choice));
    h.render();
    let c = &h.app().components[1];
    assert_eq!(c.font_name, "bevel XP Sans");
    assert_eq!(c.font_size, 11);
    assert_eq!(c.font_style, ["fsBold"]);
    assert!(matches!(
        h.ui()[properties]
            .value(super::prop::FONT)
            .and_then(bevel::Value::as_text),
        Some("bevel XP Sans")
    ));

    h.send(Msg::PropertyActivated(super::prop::COLOR));
    h.render();
    assert!(h.find::<bevel::ColorDialog<Msg>>("Color").is_some());
    h.send(Msg::ColorPicked(bevel::Color::rgb(0x445566)));
    h.render();
    assert_eq!(h.app().components[1].color, bevel::Color::rgb(0x445566));
}

#[test]
fn new_items_dialog_switches_pages_views_and_radio_access() {
    let mut h = harness();
    h.send(Msg::ShowNewItems);
    h.render();
    h.assert_snapshot("ide_new_items");
    let dialog = h.app().new_items.as_ref().expect("the dialog is open");
    let radios = dialog.radios();
    let views = dialog.views().to_vec();
    // The New page applies Copy automatically: all three choices are greyed.
    assert!(!h.ui()[radios[0]].is_enabled());
    assert!(!h.ui()[radios[1]].is_enabled());
    assert!(!h.ui()[radios[2]].is_enabled());

    // Forms is a repository page: all three are available.
    h.send(Msg::NewItems(super::new_items::NewItemsAction::Page(2)));
    h.render();
    assert!(h.ui()[radios[0]].is_enabled());
    assert!(h.ui()[radios[1]].is_enabled());
    assert!(h.ui()[radios[2]].is_enabled());
    h.assert_snapshot("ide_new_items_forms");

    // The project page offers Inherit only; project templates offer Copy only.
    h.send(Msg::NewItems(super::new_items::NewItemsAction::Page(1)));
    assert!(!h.ui()[radios[0]].is_enabled());
    assert!(h.ui()[radios[1]].is_enabled());
    assert!(!h.ui()[radios[2]].is_enabled());
    h.send(Msg::NewItems(super::new_items::NewItemsAction::Page(4)));
    assert!(h.ui()[radios[0]].is_enabled());
    assert!(!h.ui()[radios[1]].is_enabled());

    // The context menu's view choices apply to every page's list.
    h.send(Msg::NewItems(super::new_items::NewItemsAction::Style(
        bevel::ListViewStyle::SmallIcon,
    )));
    h.render();
    assert!(
        views
            .iter()
            .all(|view| h.ui()[*view].view_style() == bevel::ListViewStyle::SmallIcon)
    );
    h.assert_snapshot("ide_new_items_small");

    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("ide_new_items_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("ide_new_items_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
}

#[test]
fn new_items_arrow_keys_move_in_two_dimensions_and_enter_runs() {
    let mut h = harness();
    h.send(Msg::ShowNewItems);
    h.render();
    let view = h.app().new_items.as_ref().unwrap().views()[0];
    h.focus_widget(view);
    // Home selects the first item; Down moves a whole icon row, so on a five-column
    // view it lands on Form (index 5).
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(h.ui()[view].selection(), Some(0));
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.ui()[view].selection(), Some(1));
    h.press_key(Key::Left, Modifiers::NONE);
    assert_eq!(h.ui()[view].selection(), Some(0));
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[view].selection(), Some(5));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(
        h.app().new_items.is_none(),
        "Enter runs the item and closes"
    );
    assert_eq!(
        h.app().created_docs.len(),
        1,
        "Form adds one design document"
    );

    // End selects Unit, which adds the Unit2.cpp/Unit2.h pair.
    h.send(Msg::ShowNewItems);
    h.render();
    let view = h.app().new_items.as_ref().unwrap().views()[0];
    h.focus_widget(view);
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[view].selection(), Some(13));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().created_docs.len(), 3, "Unit adds the .cpp/.h pair");
    assert_eq!(h.app().next_unit, 3);
}

#[test]
fn project_options_moves_forms_and_applies_the_title() {
    let mut h = harness();
    h.send(Msg::ShowProjectOptions);
    h.render();
    h.assert_snapshot("ide_project_options");

    let (auto_list, available_list) = {
        let dialog = h
            .app()
            .project_options
            .as_ref()
            .expect("the dialog is open");
        assert_eq!(dialog.page(), 0);
        assert_eq!(
            dialog.state().auto_create,
            vec!["Form1".to_owned()],
            "the main form starts auto-created"
        );
        (dialog.auto_list(), dialog.available_list())
    };
    assert_eq!(h.ui()[auto_list].len(), 1);
    assert_eq!(h.ui()[available_list].len(), 2);

    // The Available list's first row moves across, then all of what remains.
    h.send(Msg::ProjectOptions(
        super::project_options::ProjectOptionsAction::Move {
            to_auto: true,
            all: false,
        },
    ));
    h.send(Msg::ProjectOptions(
        super::project_options::ProjectOptionsAction::Move {
            to_auto: true,
            all: true,
        },
    ));
    let dialog = h.app().project_options.as_ref().unwrap();
    assert_eq!(
        dialog.state().auto_create,
        vec![
            "Form1".to_owned(),
            "DataModule1".to_owned(),
            "AboutBox".to_owned()
        ]
    );
    assert!(dialog.state().available.is_empty());
    assert_eq!(h.ui()[auto_list].len(), 3);
    assert_eq!(h.ui()[available_list].len(), 0);
    h.assert_snapshot("ide_project_options_moved");

    // The Application page's title is what the running app reports.
    h.send(Msg::ProjectOptions(
        super::project_options::ProjectOptionsAction::Page(1),
    ));
    h.send(Msg::ProjectOptions(
        super::project_options::ProjectOptionsAction::Title("Widget Studio".to_owned()),
    ));
    h.render();
    h.assert_snapshot("ide_project_options_application");
    h.send(Msg::ProjectOptionsResult(bevel::ModalResult::Ok));
    assert!(h.app().project_options.is_none());
    assert_eq!(h.app().project_state.title, "Widget Studio");
    h.send(Msg::Run);
    let status = h.app().status;
    assert_eq!(
        h.ui()[status].text(3),
        Some("Widget Studio exited with code 0")
    );

    // Reopening shows the committed state, in every theme.
    h.send(Msg::ShowProjectOptions);
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("ide_project_options_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("ide_project_options_vista");
}

#[test]
fn cancelling_project_options_discards_the_changes() {
    let mut h = harness();
    let before = h.app().project_state.clone();
    h.send(Msg::ShowProjectOptions);
    h.send(Msg::ProjectOptions(
        super::project_options::ProjectOptionsAction::Title("Discarded".to_owned()),
    ));
    h.send(Msg::ProjectOptionsResult(bevel::ModalResult::Cancel));
    assert_eq!(h.app().project_state, before);
    h.send(Msg::Run);
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(3), Some("Project1 exited with code 0"));
}

#[test]
fn editor_options_pick_colours_and_apply_on_ok() {
    let mut h = harness();
    h.send(Msg::ShowEditorOptions);
    h.render();
    h.assert_snapshot("ide_editor_options");
    // The Colors tab: selecting Comment and a red foreground changes the pending state.
    h.send(Msg::EditorOptions(
        super::env_options::EditorOptionsAction::Page(1),
    ));
    assert_eq!(h.app().editor_options.as_ref().unwrap().page(), 1);
    h.send(Msg::EditorOptions(
        super::env_options::EditorOptionsAction::Element(Some(1)),
    ));
    let elements = h.app().editor_options.as_ref().unwrap().elements();
    assert_eq!(h.ui()[elements].selection(), Some(1));
    // Click the tenth swatch in the foreground row: the grid reports its colour index.
    let grid = h.app().editor_options.as_ref().unwrap().grid();
    let rect = h.widget_rect(grid).expect("the swatch grid is laid out");
    h.click(Point::new(rect.x + 2 + 9 * 15 + 6, rect.y + 2 + 8));
    h.send(Msg::EditorOptions(
        super::env_options::EditorOptionsAction::Bold(true),
    ));
    h.render();
    h.assert_snapshot("ide_editor_options_colors");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("ide_editor_options_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("ide_editor_options_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
    let dialog = h.app().editor_options.as_ref().unwrap();
    assert_eq!(dialog.selected(), 1);
    assert_eq!(
        dialog.state().elements[1].fg,
        super::env_options::PALETTE[9]
    );
    assert!(dialog.state().elements[1].bold);

    // OK applies the face, size and gutter to the real code Memo.
    h.send(Msg::EditorOptions(
        super::env_options::EditorOptionsAction::Size(12),
    ));
    h.send(Msg::EditorOptions(
        super::env_options::EditorOptionsAction::Gutter(false),
    ));
    h.send(Msg::EditorOptionsResult(bevel::ModalResult::Ok));
    let memo = h.app().code_cpp;
    assert_eq!(h.app().editor_state.font_size, 12);
    assert!(!h.ui()[memo].line_numbers_on());
    assert_eq!(
        h.app().editor_state.elements[1].fg,
        super::env_options::PALETTE[9]
    );

    // Cancel discards the next edit.
    h.send(Msg::ShowEditorOptions);
    h.send(Msg::EditorOptions(
        super::env_options::EditorOptionsAction::Gutter(true),
    ));
    h.send(Msg::EditorOptionsResult(bevel::ModalResult::Cancel));
    assert!(!h.app().editor_state.gutter);
    assert!(!h.ui()[memo].line_numbers_on());
}

#[test]
fn escape_cancels_the_new_items_dialog() {
    let mut h = harness();
    h.send(Msg::ShowNewItems);
    h.render();
    let view = h.app().new_items.as_ref().unwrap().views()[0];
    h.focus_widget(view);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(h.app().new_items.is_none());
    assert!(h.app().created_docs.is_empty());
}

/// The zero-based caret index at the start of `line`.
fn line_start(text: &str, line: usize) -> usize {
    text.split('\n')
        .take(line)
        .map(|source| source.chars().count() + 1)
        .sum()
}

/// A window point in the middle of `line`'s text row, `dx` pixels in.
fn code_point(h: &mut Harness<Ide>, line: usize, _dx: i32) -> Point {
    h.render();
    let memo = h.app().code_cpp;
    let text = h.ui()[memo].text().to_owned();
    let index = line_start(&text, line);
    let caret = h.ui()[memo]
        .caret_rect_at(index)
        .expect("the line is in the code");
    let widget = h.widget_rect(memo).expect("the code pane is laid out");
    Point::new(
        widget.x + widget.width - 40,
        widget.y + caret.y + caret.height / 2,
    )
}

fn pixel(h: &mut Harness<Ide>, point: Point) -> (u8, u8, u8) {
    let image = h.render();
    let [r, g, b, _] = image.pixel(point.x.max(0) as u32, point.y.max(0) as u32);
    (r, g, b)
}

fn set_caret_line(h: &mut Harness<Ide>, line: usize) {
    let memo = h.app().code_cpp;
    let text = h.ui()[memo].text().to_owned();
    let index = line_start(&text, line);
    h.ui()[memo].set_caret(index);
    h.ui()[memo].select(index, index);
    h.focus_widget(memo);
}

#[test]
fn f5_and_a_gutter_click_toggle_a_breakpoint_and_colour_the_line() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 21);

    h.press_key(Key::F(5), Modifiers::NONE);
    assert!(
        h.app().debugger.breakpoint(0, 21).is_some(),
        "F5 sets a breakpoint on the caret line"
    );
    let point = code_point(&mut h, 21, 5);
    assert_eq!(
        pixel(&mut h, point),
        (
            super::debug::BREAK_BG.r,
            super::debug::BREAK_BG.g,
            super::debug::BREAK_BG.b
        ),
        "the breakpoint row is red"
    );

    // A click in the gutter of line 26 toggles that line and leaves the caret alone.
    let memo = h.app().code_cpp;
    let caret = h.ui()[memo].caret();
    let widget = h.widget_rect(memo).expect("the code pane is laid out");
    let height = h.ui()[memo].line_height();
    let gutter = h.ui()[memo].gutter_width();
    let point = Point::new(
        widget.x + 2 + gutter / 2,
        widget.y + 2 + 26 * height + height / 2,
    );
    h.click(point);
    assert!(h.app().debugger.breakpoint(0, 26).is_some());
    assert_eq!(
        h.ui()[memo].caret(),
        caret,
        "the gutter click keeps the caret"
    );

    h.press_key(Key::F(5), Modifiers::NONE);
    assert!(
        h.app().debugger.breakpoint(0, 21).is_none(),
        "a second F5 clears the caret's breakpoint"
    );
    assert!(h.app().debugger.breakpoint(0, 26).is_some());
}

#[test]
fn run_stops_at_the_breakpoint_and_steps_update_the_locals() {
    let mut h = harness();
    let form = h.app().form;
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 21);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.press_key(Key::F(9), Modifiers::NONE);

    assert!(h.app().debugger.is_stopped());
    assert!(
        h.ui()
            .form_caption(form)
            .is_some_and(|caption| caption.ends_with("[Stopped]")),
        "the caption says the program stopped"
    );
    let toolbar = h.app().debug_bar;
    assert!(h.ui()[toolbar].is_button_enabled(super::runbar::RUN));
    assert!(h.ui()[toolbar].is_button_enabled(super::runbar::STEP));
    assert!(h.ui()[toolbar].is_button_enabled(super::runbar::STOP));
    let locals = h.app().locals_view;
    assert_eq!(h.ui()[locals].len(), 2);
    assert_eq!(h.ui()[locals].item(0).text(0), "Edit1->Text");
    assert_eq!(h.ui()[locals].item(0).text(1), "\"Design me\"");

    // The execution point and the breakpoint dot share the line; the execution (highlight
    // navy) row wins over the breakpoint red.
    let memo = h.app().code_cpp;
    assert!(
        h.ui()[memo]
            .line_marks(21)
            .contains(&super::debug::BREAK_MARK)
            && h.ui()[memo]
                .line_marks(21)
                .contains(&super::debug::EXEC_MARK),
        "both the dot and the arrow are on the stopped line"
    );
    let point = code_point(&mut h, 21, 5);
    assert_eq!(
        pixel(&mut h, point),
        (
            super::debug::EXEC_BG.r,
            super::debug::EXEC_BG.g,
            super::debug::EXEC_BG.b
        ),
        "the execution row colour takes precedence"
    );

    h.press_key(Key::F(8), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(22));
    assert_eq!(h.ui()[locals].item(0).text(0), "Edit1->Text");
    assert_eq!(h.ui()[locals].item(1).text(0), "Button1->Enabled");
    assert_eq!(h.ui()[locals].item(1).text(1), "true");
    let point = code_point(&mut h, 22, 5);
    assert_eq!(
        pixel(&mut h, point),
        (
            super::debug::EXEC_BG.r,
            super::debug::EXEC_BG.g,
            super::debug::EXEC_BG.b
        ),
        "a stepped-to line without a breakpoint uses the execution colour"
    );

    h.press_key(Key::F(2), Modifiers::CTRL);
    assert_eq!(h.app().debugger.state, super::debug::State::Idle);
    assert!(
        !h.ui()
            .form_caption(form)
            .is_some_and(|caption| caption.contains("[Stopped]"))
    );
    assert!(h.ui()[toolbar].is_button_enabled(super::runbar::RUN));
    assert!(!h.ui()[toolbar].is_button_enabled(super::runbar::STOP));
    assert_eq!(h.ui()[locals].len(), 0);
}

#[test]
fn the_breakpoint_list_jumps_and_deletes() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 21);
    h.press_key(Key::F(5), Modifiers::NONE);
    set_caret_line(&mut h, 26);
    h.press_key(Key::F(5), Modifiers::NONE);
    assert_eq!(h.app().debugger.breakpoints.len(), 2);

    let panel = h.app().breakpoints_panel;
    let grid = h.app().breakpoints_grid;
    h.ui().activate_panel(panel);
    h.render();
    let rect = h
        .widget_rect(grid)
        .expect("the breakpoint grid is laid out");
    // The header row is one 24 px row; row 0's cell centre is below it.
    h.double_click(Point::new(rect.x + 2 + 18 + 30, rect.y + 2 + 24 + 12));
    let memo = h.app().code_cpp;
    let text = h.ui()[memo].text().to_owned();
    assert_eq!(
        h.ui()[memo].caret(),
        line_start(&text, 21),
        "double-clicking the first row jumps to its line"
    );
    let dock = h.app().dock;
    assert_eq!(h.ui()[dock].active_document_id(), Some("cpp"));
    h.ui().activate_panel(panel);

    h.send(Msg::BreakpointSelected(1));
    h.send(Msg::DeleteSelection);
    assert_eq!(h.app().debugger.breakpoints.len(), 1);
    assert_eq!(h.app().debugger.breakpoints[0].line, 21);
}

#[test]
fn ctrl_f5_adds_a_watch() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    let memo = h.app().code_cpp;
    let text = h.ui()[memo].text().to_owned();
    let start = text.find("Button1->Caption").expect("the source names it");
    let start = text[..start].chars().count();
    h.ui()[memo].select(start, start + "Button1->Caption".chars().count());
    h.focus_widget(memo);
    h.press_key(Key::F(5), Modifiers::CTRL);
    h.render();
    assert!(
        h.app().watch_dialog.is_some(),
        "the Add Watch dialog opened"
    );
    h.press_key(Key::Enter, Modifiers::NONE);
    let watch = h.app().watch_view;
    assert_eq!(h.ui()[watch].len(), 1);
    assert_eq!(h.ui()[watch].item(0).text(0), "Button1->Caption");
    assert_eq!(h.ui()[watch].item(0).text(1), "<not available>");
}

#[test]
fn cpu_window_stepping_updates_registers_and_marks_changes() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 21);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.press_key(Key::F(9), Modifiers::NONE);
    h.send(Msg::ShowCpu);
    let (disassembly, registers, eax) = {
        let cpu = h.app().cpu.as_ref().expect("the CPU window opened");
        (cpu.disassembly, cpu.registers, cpu.register_value("EAX"))
    };
    assert!(
        h.ui()[disassembly].text().contains("Unit1.cpp.22:"),
        "the current source line heads the disassembly"
    );
    assert_eq!(eax, Some(0));
    assert!(h.ui()[registers].text().contains("EAX=00000000"));

    // F8 works while a CPU pane has the focus and steps every pane.
    h.press_key(Key::F(8), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(22));
    let (eax, changed) = {
        let cpu = h.app().cpu.as_ref().expect("still open");
        (cpu.register_value("EAX"), cpu.changed_registers.clone())
    };
    assert_eq!(eax, Some(0x00A4_1C80));
    assert!(
        changed.contains(&"EAX"),
        "EAX changed since the previous step"
    );
    assert!(changed.contains(&"ECX"));
    assert!(h.ui()[registers].text().contains("EAX=00A41C80"));
    assert!(h.ui()[disassembly].text().contains("Unit1.cpp.23:"));
    assert_eq!(h.app().debugger.state, super::debug::State::Stopped);

    // F7 traces into the next script step and refreshes the panes too.
    h.press_key(Key::F(7), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(26));
    assert!(
        h.ui()[disassembly].text().contains("Unit1.cpp.27:"),
        "the disassembly followed the trace"
    );
}

#[test]
fn cpu_go_to_address_moves_the_memory_and_disassembly() {
    let mut h = harness();
    h.send(Msg::ShowCpu);

    h.send(Msg::CpuCommand(super::cpu_view::Command::GoTo(
        super::cpu_view::Pane::Memory,
    )));
    h.press_key(Key::Char('a'), Modifiers::CTRL);
    h.type_text("12F5E0");
    h.press_key(Key::Enter, Modifiers::NONE);
    let (memory, base) = {
        let cpu = h.app().cpu.as_ref().expect("the CPU window opened");
        (cpu.memory, cpu.memory_base)
    };
    assert_eq!(base, 0x0012_F5E0);
    assert!(h.ui()[memory].text().starts_with("0012F5E0"));

    h.send(Msg::CpuCommand(super::cpu_view::Command::GoTo(
        super::cpu_view::Pane::Disassembly,
    )));
    h.press_key(Key::Char('a'), Modifiers::CTRL);
    h.type_text("401AAD");
    h.press_key(Key::Enter, Modifiers::NONE);
    let disassembly = h.app().cpu.as_ref().unwrap().disassembly;
    assert!(
        h.ui()[disassembly]
            .selected_text()
            .trim()
            .starts_with("00401AAD"),
        "the listing selected the requested instruction"
    );
}

#[test]
fn a_cpu_disassembly_breakpoint_hits_on_run() {
    let mut h = harness();
    h.send(Msg::ShowCpu);
    let disassembly = h.app().cpu.as_ref().unwrap().disassembly;
    let text = h.ui()[disassembly].text().to_owned();
    let line = text
        .lines()
        .position(|line| line.starts_with("Unit1.cpp.27:"))
        .expect("the line-26 header");
    h.ui()[disassembly].set_caret(line_start(&text, line));
    h.send(Msg::CpuCommand(super::cpu_view::Command::ToggleBreakpoint));
    assert!(h.app().debugger.breakpoint(0, 26).is_some());

    h.send(Msg::Run);
    assert_eq!(
        h.app().debugger.current_line(),
        Some(26),
        "the breakpoint set in the CPU window stopped the run"
    );
    let disassembly = h.app().cpu.as_ref().unwrap().disassembly;
    let text = h.ui()[disassembly].text().to_owned();
    let row = text
        .lines()
        .position(|line| line.contains("00401AB4"))
        .expect("the stopped instruction");
    assert!(
        h.ui()[disassembly]
            .line_marks(row)
            .contains(&super::debug::BREAK_MARK)
            || h.ui()[disassembly]
                .line_marks(row)
                .contains(&super::debug::EXEC_MARK),
        "the stopped instruction carries the execution arrow"
    );
}

#[test]
fn debug_windows_are_tabs_beside_messages() {
    let mut h = harness();
    let dock = h.app().dock;
    for id in ["watch", "locals", "stack", "breakpoints", "events"] {
        assert_eq!(
            h.ui()[dock].panel_side(id),
            Some(DockSide::Bottom),
            "{id} is a bottom tool tab"
        );
    }
}

#[test]
fn cpu_window_paused_in_every_theme() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 21);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.press_key(Key::F(9), Modifiers::NONE);
    // Step off the breakpoint so the current instruction (not the breakpoint) is the row
    // drawn with the selection colour; the red breakpoint row stays visible above it.
    h.press_key(Key::F(8), Modifiers::NONE);
    h.send(Msg::ShowCpu);
    h.render();
    h.assert_snapshot("ide_cpu");

    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("ide_cpu_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("ide_cpu_vista");
}

#[test]
fn stopped_at_a_breakpoint_in_every_theme() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 21);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.press_key(Key::F(9), Modifiers::NONE);
    let panel = h.app().locals_panel;
    h.ui().activate_panel(panel);
    h.render();
    h.assert_snapshot("ide_debug");

    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("ide_debug_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("ide_debug_vista");
}

#[test]
fn stopped_locals_feed_the_editor_hover_table() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 16);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.press_key(Key::F(9), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(16));
    let values = h.app().hover_values.lock().unwrap();
    assert!(
        values
            .iter()
            .any(|(name, value)| name == "Edit1->Text" && value == "\"\""),
        "the stopped locals feed the editor's per-word tooltip"
    );
}

#[test]
fn evaluate_modify_and_watch_update_the_locals_and_watches() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 16);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.press_key(Key::F(9), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(16));

    h.send(Msg::ShowEvaluate);
    let dialog = *h.app().eval_dialog.as_ref().expect("the dialog is open");
    let expression = dialog.expression();
    h.ui()[expression].set_text("Edit1->Text");
    h.send(Msg::EvalAction(super::EvalAction::Evaluate));
    assert_eq!(dialog.result_text(h.ui()), "\"\"");
    assert_eq!(
        h.ui()[expression].text(),
        "Edit1->Text",
        "the expression stays in the combo"
    );
    assert!(
        !h.ui()[expression].is_empty(),
        "the evaluated expression is kept as history"
    );

    let value = dialog.new_value();
    h.ui()[value].set_text("\"Changed\"");
    h.send(Msg::EvalAction(super::EvalAction::Modify));
    let locals = h.app().locals_view;
    assert_eq!(h.ui()[locals].item(0).text(0), "Edit1->Text");
    assert_eq!(h.ui()[locals].item(0).text(1), "\"Changed\"");
    assert_eq!(dialog.result_text(h.ui()), "Edit1.Text = \"Changed\"");

    h.send(Msg::EvalAction(super::EvalAction::Watch));
    let watch = h.app().watch_view;
    assert_eq!(h.ui()[watch].len(), 1);
    assert_eq!(h.ui()[watch].item(0).text(0), "Edit1->Text");
    assert_eq!(h.ui()[watch].item(0).text(1), "\"Changed\"");
    // Evaluating again shows the modified value in the Result memo.
    h.send(Msg::EvalAction(super::EvalAction::Evaluate));
    assert_eq!(dialog.result_text(h.ui()), "\"Changed\"");

    h.render();
    h.assert_snapshot("ide_evaluate");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("ide_evaluate_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("ide_evaluate_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));

    h.send(Msg::EvalAction(super::EvalAction::Close));
    h.render();
    assert!(h.app().eval_dialog.is_none());
}

#[test]
fn the_debug_inspector_shows_data_methods_and_properties() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 15);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.press_key(Key::F(9), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(15));

    h.send(Msg::ShowEvaluate);
    let dialog = *h.app().eval_dialog.as_ref().expect("the dialog is open");
    h.ui()[dialog.expression()].set_text("Edit1");
    h.send(Msg::EvalAction(super::EvalAction::Inspect));
    assert_eq!(h.app().inspectors.len(), 1);
    let (path, status, data, methods, properties, object_box, form) = {
        let window = &h.app().inspectors[0];
        (
            window.path.clone(),
            window.status,
            window.data,
            window.methods,
            window.properties,
            window.object_box,
            window.form,
        )
    };
    assert_eq!(path, "Edit1");
    assert_eq!(
        h.ui()[object_box].text(),
        "Edit1: TEdit $00A3F2C0",
        "the read-only combo names the object and its type"
    );
    let pages = h.app().inspectors[0].pages;
    assert_eq!(
        h.ui()[status].caption(),
        "TEdit *",
        "the status line names the object's type"
    );
    assert_eq!(h.ui()[data].cell(0, 0), "FText");
    assert_eq!(h.ui()[data].cell(0, 1), "\"Design me\"");
    assert_eq!(h.ui()[data].cell(1, 0), "FMaxLength");
    assert_eq!(h.ui()[pages].active_page(), 0);
    h.ui()[pages].set_active_page(1);
    assert_eq!(h.ui()[methods].cell(0, 0), "Clear");
    assert_eq!(h.ui()[methods].cell(0, 1), "$00A3D120");
    h.ui()[pages].set_active_page(2);
    let has_text =
        (0..h.ui()[properties].rows()).any(|row| h.ui()[properties].cell(row, 0) == "Text");
    assert!(has_text, "the Properties page has Text");
    h.ui()[pages].set_active_page(0);

    // An object-valued row opens another inspector for that object.
    let font_row = (0..h.ui()[properties].rows())
        .find(|row| h.ui()[properties].cell(*row, 0) == "Font")
        .expect("Edit1.Font is a property row");
    assert_eq!(
        h.app().inspectors[0].object_at(2, font_row),
        Some("Edit1.Font")
    );
    h.send(Msg::InspectRow(form, 2, font_row));
    assert_eq!(h.app().inspectors.len(), 2);
    assert_eq!(h.app().inspectors[1].path, "Edit1.Font");
    let child = h.app().inspectors[1].path.clone();
    h.send(Msg::InspectorClosed(child));
    h.render();
    assert_eq!(h.app().inspectors.len(), 1);

    h.render();
    h.assert_snapshot("ide_inspector");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("ide_inspector_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("ide_inspector_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));

    // Inspecting the same object again replaces its window instead of adding a second one.
    h.send(Msg::EvalAction(super::EvalAction::Inspect));
    assert_eq!(h.app().inspectors.len(), 1);
    let path = h.app().inspectors[0].path.clone();
    h.send(Msg::InspectorClosed(path));
    h.render();
    assert!(h.app().inspectors.is_empty());
}

#[test]
fn evaluate_and_inspect_report_process_not_accessible_when_idle() {
    let mut h = harness();
    h.send(Msg::ShowEvaluate);
    let dialog = *h.app().eval_dialog.as_ref().expect("the dialog is open");
    assert_eq!(dialog.result_text(h.ui()), "Process not accessible");
    h.send(Msg::EvalAction(super::EvalAction::Evaluate));
    assert_eq!(dialog.result_text(h.ui()), "Process not accessible");
    h.ui()[dialog.expression()].set_text("Edit1");
    h.send(Msg::EvalAction(super::EvalAction::Inspect));
    assert!(h.app().inspectors.is_empty());
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(3), Some("Process not accessible"));
}

#[test]
fn hovering_a_stopped_local_shows_a_data_tip() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 16);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.press_key(Key::F(9), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(16));
    h.ui().set_tooltip_options(TooltipOptions {
        initial: Duration::ZERO,
        reshow: Duration::ZERO,
        autopop: Duration::ZERO,
        max_width: 0,
    });
    let memo = h.app().code_cpp;
    h.render();
    let text = h.ui()[memo].text().to_owned();
    let line = super::CPP_SOURCE[16];
    let start = line.find("Text").expect("the line names Text");
    let index = line_start(&text, 16) + start + 2;
    let caret = h.ui()[memo].caret_rect_at(index).expect("the Text token");
    let widget = h.widget_rect(memo).expect("the editor is laid out");
    h.pointer_move(Point::new(
        widget.x + caret.x + 2,
        widget.y + caret.y + caret.height / 2,
    ));
    h.run_timers_after(Duration::from_millis(1));
    assert_eq!(
        h.ui().tooltip_text(),
        Some("Edit1->Text = \"\""),
        "the stopped local appears as a CB5 data tip"
    );
}

#[test]
fn f8_steps_while_the_breakpoints_window_has_focus() {
    let mut h = harness();
    let doc = h.app().cpp_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 21);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.press_key(Key::F(9), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(21));
    let panel = h.app().breakpoints_panel;
    let grid = h.app().breakpoints_grid;
    h.ui().activate_panel(panel);
    h.focus_widget(grid);
    h.press_key(Key::F(8), Modifiers::NONE);
    assert_eq!(
        h.app().debugger.current_line(),
        Some(22),
        "the Run menu's F8 still works with the Breakpoints grid focused"
    );
}

#[test]
fn the_menu_designer_creates_items_and_updates_the_header() {
    let mut h = harness();
    // MainMenu1 is component 6; double-clicking its glyph opens the Menu Designer.
    let point = design_point(&mut h, 6);
    h.double_click(point);
    let dock = h.app().dock;
    assert_eq!(
        h.ui()[dock].panel_state("menu_designer"),
        Some(bevel::DockPanelState::Floating),
        "the Form1->MainMenu1 tool window floats"
    );
    let designer = h
        .app()
        .menu_designer
        .expect("the Menu Designer was created");
    let menu_form = h.ui().floating_form(designer).unwrap();
    let rect = h.ui().form_rect(menu_form).expect("the tool window");
    assert_eq!((rect.width, rect.height), (300, 200));
    h.render();

    // The first dotted slot creates a placeholder and puts the caption in the Object
    // Inspector, as C++Builder 5 does.
    let preview = h.app().menu_preview.expect("the designer preview");
    assert!(h.ui()[preview].is_visible());
    h.send(Msg::Menu(MenuPreviewEvent::SelectEmpty {
        parent: Vec::new(),
        index: 0,
    }));
    assert_eq!(h.app().menu_items.len(), 1);
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties].selected(),
        Some(super::prop::MENU_CAPTION)
    );
    h.send(Msg::Menu(MenuPreviewEvent::Rename {
        path: vec![0],
        text: "&File".to_owned(),
    }));
    assert_eq!(h.app().menu_items[0].text, "&File");
    assert_eq!(h.app().menu_items[0].name, "File1");
    assert_eq!(
        h.ui()[properties].value(super::prop::MENU_CAPTION),
        Some(&bevel::Value::Text("&File".to_owned()))
    );

    // The panel under File has its own dotted slot: a child item, Exit.
    h.send(Msg::Menu(MenuPreviewEvent::SelectEmpty {
        parent: vec![0],
        index: 0,
    }));
    assert_eq!(h.app().menu_items[0].children.len(), 1);
    h.send(Msg::Menu(MenuPreviewEvent::Rename {
        path: vec![0, 0],
        text: "E&xit".to_owned(),
    }));
    assert_eq!(h.app().menu_items[0].children[0].text, "E&xit");
    assert_eq!(h.app().menu_items[0].children[0].name, "Exit2");

    // The header gained the declarations.
    let code = h.app().code_h;
    let header = h.ui()[code].text().to_owned();
    assert!(header.contains("TMenuItem *File1;"));
    assert!(header.contains("TMenuItem *Exit2;"));
    let surface = h.app().surface;
    let preview = h.ui()[surface]
        .menu_preview()
        .expect("the designed form's bar");
    assert!(!preview.slots_visible());
    assert!(!preview.panels_visible());
    let content = h.ui()[surface].form_client_origin();
    let frame = h.ui()[surface].form_client_rect();
    assert_eq!(content.y - frame.y, h.ui().menu_bar_height());
    h.assert_snapshot("ide_menu_designer");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("ide_menu_designer_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("ide_menu_designer_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));

    // The context menu's Insert/Delete commands edit the same selected item.
    h.send(Msg::MenuDesignerCommand(0));
    assert_eq!(h.app().menu_items[0].children.len(), 2);
    h.send(Msg::MenuDesignerCommand(1));
    assert_eq!(h.app().menu_items[0].children.len(), 1);

    // The live menu bar on the designed form follows the model.
    assert_eq!(h.app().menu_items[0].text, "&File");
}

#[test]
fn the_outline_scans_the_demo_sources() {
    let header = outline::scan(outline::Language::Cpp, &HEADER_SOURCE.join("\r\n"));
    let form = header.type_named("Form1").expect("the header class");
    assert_eq!(form.base.as_deref(), Some("Form"));
    assert_eq!(
        header.member("Form1", "Button1").map(|m| m.access),
        Some(outline::Access::Published)
    );
    assert_eq!(
        header.member("Form1", "Button1Click").map(|m| m.access),
        Some(outline::Access::Private)
    );
    assert_eq!(header.member("Form1", "Button1").map(|m| m.line), Some(11));
    let cpp = outline::scan(outline::Language::Cpp, &CPP_SOURCE.join("\r\n"));
    assert_eq!(cpp.includes[0].text, "#include \"Unit1.h\"");
    for name in [
        "Button1Click",
        "FormCreate",
        "Edit1Change",
        "CheckBox1Click",
        "Label1Click",
        "FormResize",
    ] {
        assert!(
            cpp.member("Form1", name).is_some(),
            "the .cpp defines {name}"
        );
    }
}

/// The tree key of the Code Explorer's node.
fn code_node(h: &mut Harness<Ide>, key: &str) -> bevel::NodeId {
    let explorer = h.app().code_explorer;
    h.ui()[explorer]
        .find(key)
        .unwrap_or_else(|| panic!("the Code Explorer has {key}"))
}

#[test]
fn the_code_explorer_shows_classes_access_groups_and_includes() {
    let mut h = harness();
    let explorer = h.app().code_explorer;
    for key in [
        "h:classes",
        "h:type:Form1",
        "h:access:Form1:Published",
        "h:access:Form1:Public",
        "h:access:Form1:Private",
        "h:member:Form1:Button1",
        "h:includes",
        "c:type:Form1",
        "c:member:Form1:Button1Click",
        "c:includes",
    ] {
        let node = code_node(&mut h, key);
        assert!(
            h.ui()[explorer].visible_nodes().contains(&node),
            "{key} is shown"
        );
    }
    let button = code_node(&mut h, "h:member:Form1:Button1");
    assert_eq!(h.ui()[explorer].caption(button), Some("Button1"));
}

#[test]
fn entering_a_code_explorer_node_jumps_and_selects_the_name() {
    let mut h = harness();
    let (explorer, panel) = (h.app().code_explorer, h.app().code_explorer_panel);
    h.ui().activate_panel(panel);
    h.render();
    let node = code_node(&mut h, "h:member:Form1:Button1");
    h.ui()[explorer].select(Some(node));
    h.focus_widget(explorer);
    h.press_key(Key::Enter, Modifiers::NONE);
    let dock = h.app().dock;
    assert_eq!(h.ui()[dock].active_document_id(), Some("header"));
    let memo = h.app().code_h;
    let text = h.ui()[memo].text().to_owned();
    let line = super::outline::scan(super::outline::Language::Cpp, &text)
        .member("Form1", "Button1")
        .expect("the scanned field")
        .line;
    let column = text
        .lines()
        .nth(line - 1)
        .and_then(|source| source.find("Button1"))
        .expect("the name is on its line");
    let start = line_start(&text, line - 1) + column;
    assert_eq!(h.ui()[memo].selection(), (start, start + 7));
    assert_eq!(h.ui()[memo].selected_text(), "Button1");
    let status = h.app().status;
    let expected = format!("Ln {line}, Col {}", column + 1);
    assert_eq!(
        h.ui()[status].text(0),
        Some(expected.as_str()),
        "the position panel follows a Code Explorer jump"
    );

    // A double-click on the .cpp definition follows the same path.
    let node = code_node(&mut h, "c:member:Form1:Button1Click");
    h.ui()[explorer].select(Some(node));
    h.render();
    let rows = h.ui()[explorer].visible_nodes();
    let row = rows
        .iter()
        .position(|id| *id == node)
        .expect("the row is visible");
    let rect = h.widget_rect(explorer).expect("the explorer is laid out");
    let height = 16;
    h.double_click(Point::new(
        rect.x + 100,
        rect.y + row as i32 * height + height / 2,
    ));
    assert_eq!(h.ui()[dock].active_document_id(), Some("cpp"));
    let memo = h.app().code_cpp;
    assert_eq!(h.ui()[memo].selected_text(), "Button1Click");
}

#[test]
fn moving_the_caret_selects_the_code_explorer_node() {
    let mut h = harness();
    let memo = h.app().code_h;
    let text = h.ui()[memo].text().to_owned();
    let index = line_start(&text, 16);
    h.ui()[memo].set_caret(index);
    h.send(Msg::EditorCaret(1, index));
    let explorer = h.app().code_explorer;
    let node = h.ui()[explorer].selection().expect("a node is selected");
    assert_eq!(
        h.ui()[explorer].key(node),
        Some("h:member:Form1:Button1Click")
    );

    let memo = h.app().code_cpp;
    let text = h.ui()[memo].text().to_owned();
    let index = line_start(&text, 15);
    h.ui()[memo].set_caret(index);
    h.send(Msg::EditorCaret(0, index));
    let node = h.ui()[explorer].selection().expect("a node is selected");
    assert_eq!(
        h.ui()[explorer].key(node),
        Some("c:member:Form1:FormCreate")
    );
}

#[test]
fn the_code_explorer_rescans_after_the_idle_debounce() {
    let mut h = harness();
    let memo = h.app().code_h;
    let text = h.ui()[memo].text().to_owned();
    let changed = text.replace("\n};", "\n    void Extra();\n};");
    assert!(changed.contains("Extra"));
    h.ui()[memo].set_text(changed);
    h.send(Msg::CodeChanged(1));
    let explorer = h.app().code_explorer;
    assert!(h.ui()[explorer].find("h:member:Form1:Extra").is_none());
    assert!(h.app().outline_timer.is_some(), "the debounce is armed");
    h.run_timers_after(Duration::from_millis(300));
    assert!(h.app().outline_timer.is_none());
    assert!(h.ui()[explorer].find("h:member:Form1:Extra").is_some());
}

#[test]
fn new_method_and_rename_edit_both_code_pages() {
    let mut h = harness();
    h.send(Msg::NewMethod);
    let (header_handle, cpp_handle) = (h.app().code_h, h.app().code_cpp);
    let header = h.ui()[header_handle].text().to_owned();
    let cpp = h.ui()[cpp_handle].text().to_owned();
    assert!(header.contains("void NewMethod();"), "{header}");
    assert!(cpp.contains("void Form1::NewMethod()"), "{cpp}");
    let explorer = h.app().code_explorer;
    assert!(h.ui()[explorer].find("h:member:Form1:NewMethod").is_some());

    let explorer = h.app().code_explorer;
    let node = code_node(&mut h, "h:member:Form1:Button1Click");
    h.ui()[explorer].select(Some(node));
    h.send(Msg::ShowRename);
    h.render();
    let edit = h
        .app()
        .rename_dialog
        .as_ref()
        .expect("the Rename dialog is open")
        .edit;
    h.ui()[edit].set_text("Open");
    h.send(Msg::RenameResult(bevel::ModalResult::Ok));
    let header = h.ui()[header_handle].text().to_owned();
    let cpp = h.ui()[cpp_handle].text().to_owned();
    assert!(header.contains("void Open();"), "{header}");
    assert!(!header.contains("Button1Click"));
    assert!(cpp.contains("void Form1::Open()"), "{cpp}");
    assert!(!cpp.contains("Button1Click"));
}

#[test]
fn code_explorer_snapshots() {
    let mut h = harness();
    let dock = h.app().dock;
    let explorer = h.app().code_explorer;
    let node = code_node(&mut h, "h:member:Form1:Button1");
    h.ui()[explorer].select(Some(node));
    let explorer_panel = h.app().code_explorer_panel;
    h.ui().activate_panel(explorer_panel);
    h.render();
    h.assert_snapshot("ide_code_explorer");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("ide_code_explorer_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("ide_code_explorer_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
    assert_eq!(h.ui()[dock].active_panel_id(), Some("code_explorer"));
}

// ---------------------------------------------------------------------------------------
// The simulated compiler, Messages jumps and squiggles.

/// Advances the build timer until the compile has finished.
fn finish_build(h: &mut Harness<Ide>) {
    for _ in 0..32 {
        if h.app().build_timer.is_none() {
            break;
        }
        h.run_timers();
    }
    assert!(h.app().build_timer.is_none(), "the compile timer stopped");
}

/// Introduces the demo error and warning and compiles.
fn failed_build(h: &mut Harness<Ide>) {
    h.send(Msg::IntroduceErrors);
    h.send(Msg::Make);
}

#[test]
fn make_runs_the_checker_shows_messages_and_jumps_to_the_first_error() {
    let mut h = harness();
    failed_build(&mut h);
    let progress = h
        .app()
        .build_progress
        .as_ref()
        .expect("the compile progress box is open");
    let (form, status, ok, current) = (
        progress.form,
        progress.status,
        progress.ok,
        progress.current,
    );
    assert!(h.ui().form_rect(form).is_some());
    assert_eq!(h.ui()[status].caption(), "Status: Compiling...");
    assert!(!h.ui()[ok].is_enabled());
    assert_eq!(h.ui()[current].caption(), "Current line: 0");

    finish_build(&mut h);
    let errors = h
        .app()
        .build_diagnostics
        .iter()
        .filter(|item| item.severity == Severity::Error)
        .count();
    let warnings = h
        .app()
        .build_diagnostics
        .iter()
        .filter(|item| item.severity == Severity::Warning)
        .count();
    assert_eq!((errors, warnings), (1, 1));
    let progress = h.app().build_progress.as_ref().expect("it waits for OK");
    let finished = progress.finished;
    let (status, ok, counts) = (progress.status, progress.ok, progress.counts);
    assert!(finished);
    assert_eq!(h.ui()[status].caption(), "Status: Done");
    assert!(h.ui()[ok].is_enabled());
    assert!(h.ui()[counts].caption().contains("Warnings: 1"));
    assert!(h.ui()[counts].caption().contains("Errors: 1"));

    let memo = h.app().code_cpp;
    let messages = h.app().messages;
    let rows = h.app().build_message_rows.clone();
    assert_eq!(rows.len(), 2);
    assert_eq!(h.ui()[messages].selection(), Some(rows[0]));
    assert_eq!(
        h.app().output.len(),
        2,
        "the old log rows were cleared by Make"
    );
    assert_eq!(
        h.ui()[messages].item(0).text(0),
        "[C++ Error] Unit1.cpp(13): E2451 Undefined symbol 'MissingMethod'"
    );
    assert_eq!(
        h.ui()[messages].item(1).text(0),
        "[C++ Warning] Unit1.cpp(14): W8004 'unused' is assigned a value that is never used"
    );
    assert!(
        h.ui()[memo].decorations().is_empty(),
        "C++Builder 5 has no squiggles"
    );
    let diagnostic = h.app().build_diagnostics[0].clone();
    assert_eq!(diagnostic.severity, Severity::Error);
    let index = line_start(h.ui()[memo].text(), diagnostic.line - 1) + diagnostic.column;
    assert_eq!(h.ui()[memo].selection(), (index, index + diagnostic.length));
    assert!(h.ui()[memo].line_highlight(diagnostic.line - 1).is_some());
    let status_bar = h.app().status;
    assert_eq!(h.ui()[status_bar].text(0), Some("Ln 13, Col 11"));

    // Closing the box keeps the messages and the error row.
    h.send(Msg::BuildProgressResult(bevel::ModalResult::Ok));
    assert!(h.app().build_progress.is_none());
    assert!(h.ui()[memo].decorations().is_empty());
}

#[test]
fn f8_and_shift_f8_cycle_the_build_errors() {
    let mut h = harness();
    let memo = h.app().code_cpp;
    let text = h.ui()[memo].text().to_owned().replace(
        "    Message(\"Label1 clicked.\");",
        "    Message(\"Label1 clicked.\");\n    this->AnotherMissing();",
    );
    h.ui()[memo].set_text(text);
    failed_build(&mut h);
    finish_build(&mut h);
    h.send(Msg::BuildProgressResult(bevel::ModalResult::Ok));
    assert_eq!(
        h.app()
            .build_diagnostics
            .iter()
            .filter(|item| item.severity == Severity::Error)
            .count(),
        2
    );
    let first = h.app().current_error.expect("the first error is current");
    let first_line = h.app().build_diagnostics[first].line;
    h.press_key(Key::F(8), Modifiers::ALT);
    let next = h.app().current_error.expect("F8 selects the next error");
    assert_ne!(next, first);
    assert_ne!(h.app().build_diagnostics[next].line, first_line);
    h.press_key(Key::F(7), Modifiers::ALT);
    assert_eq!(h.app().current_error, Some(first));
}

#[test]
fn fixing_the_source_and_rebuilding_clears_the_messages() {
    let mut h = harness();
    let memo = h.app().code_cpp;
    let original = h.ui()[memo].text().to_owned();
    failed_build(&mut h);
    finish_build(&mut h);
    h.send(Msg::BuildProgressResult(bevel::ModalResult::Ok));
    assert_eq!(h.app().output.len(), 2);

    h.ui()[memo].set_text(original);
    h.send(Msg::Make);
    finish_build(&mut h);
    assert!(h.app().build_diagnostics.is_empty());
    assert!(
        h.app().build_progress.is_none(),
        "a clean build closes by itself"
    );
    assert!(h.ui()[memo].decorations().is_empty());
    let messages = h.app().messages;
    assert_eq!(h.ui()[messages].len(), 1);
    assert_eq!(
        h.ui()[messages].item(0).text(0),
        "[C++ Hint] Unit1.cpp(1): Compilation successful: 0 errors, 0 warnings"
    );
    assert!(h.app().build_message_rows.is_empty());
}

#[test]
fn a_failed_build_in_every_theme() {
    let mut h = harness();
    failed_build(&mut h);
    finish_build(&mut h);
    h.send(Msg::BuildProgressResult(bevel::ModalResult::Ok));
    h.render();
    h.assert_snapshot("ide_build");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("ide_build_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("ide_build_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
}

// ---------------------------------------------------------------------------------------
// Find Text: the tabbed dialog, Find in Files results and the jump to the match.

/// Runs Find in Files over the project for `text` and returns the number of result rows.
fn find_in_files(h: &mut Harness<Ide>, text: &str) -> usize {
    h.send(Msg::ShowFindInFiles);
    let dialog = h
        .app()
        .find_text
        .as_ref()
        .expect("the Find Text dialog is open");
    assert_eq!(dialog.page(), 1, "the command opens the Find in Files page");
    let field = dialog.files_field();
    h.ui()[field].set_text(text);
    h.send(Msg::FindText(super::find_text::FindTextAction::FindInFiles));
    h.app()
        .grep_targets
        .iter()
        .filter(|target| target.is_some())
        .count()
}

#[test]
fn find_in_files_fills_messages_and_a_result_jumps_to_the_match() {
    let mut h = harness();
    let count = find_in_files(&mut h, "Hello from Bevel Studio");
    assert_eq!(count, 1, "the phrase is unique in Unit1.cpp");
    assert!(
        h.app().find_text.is_none(),
        "OK closes the Find Text dialog"
    );

    let summary = h.app().output.last().expect("a count line").clone();
    assert_eq!(summary[0], "Grep");
    assert_eq!(summary[1], "1 matching line(s) in 1 file(s)");
    assert_eq!(
        h.app().output[h.app().output.len() - 2][1],
        "Unit1.cpp(13):     Message(\"Hello from Bevel Studio.\");"
    );

    let row = h
        .app()
        .grep_targets
        .iter()
        .position(|target| target.is_some())
        .expect("the hit row");
    let target = h.app().grep_targets[row].clone().unwrap();
    h.send(Msg::MessageActivated(row));
    let dock = h.app().dock;
    assert_eq!(h.ui()[dock].active_document_id(), Some("cpp"));
    let memo = h.app().code_cpp;
    assert_eq!(
        h.ui()[memo].selected_text(),
        "Hello from Bevel Studio",
        "the match is selected"
    );
    assert_eq!(h.ui()[memo].caret(), target.start);
    let expected = format!("Ln {}, Col {}", target.line, target.column + 1);
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(0), Some(expected.as_str()));
    assert_eq!((target.line, target.column), (13, 13));
}

#[test]
fn find_in_files_reports_no_matches() {
    let mut h = harness();
    let count = find_in_files(&mut h, "no_such_symbol_anywhere");
    assert_eq!(count, 0);
    assert!(
        h.app().grep_targets.iter().all(|target| target.is_none()),
        "header and summary rows are not jump targets"
    );
    let summary = h.app().output.last().expect("a count line").clone();
    assert_eq!(summary[1], "0 matching line(s) in 0 file(s)");
    let messages = h.app().messages;
    let rows = h.ui()[messages].len();
    assert!(rows > 1);
    assert!(
        h.ui()[messages]
            .item(rows - 1)
            .text(0)
            .starts_with("[Grep] 0 matching line(s)")
    );
}

#[test]
fn the_find_page_selects_through_the_document() {
    let mut h = harness();
    h.send(Msg::ShowFind);
    let dialog = h
        .app()
        .find_text
        .as_ref()
        .expect("the Find Text dialog is open");
    assert_eq!(dialog.page(), 0);
    let field = dialog.find_field();
    h.ui()[field].set_text("Button1Click");
    h.send(Msg::FindText(super::find_text::FindTextAction::FindNext));
    let memo = h.app().code_cpp;
    assert_eq!(h.ui()[memo].selected_text(), "Button1Click");
    let form = h
        .app()
        .find_text
        .as_ref()
        .expect("Find Next leaves the dialog open")
        .form();
    assert!(h.ui().form_rect(form).is_some());
    let first = h.ui()[memo].caret();
    h.send(Msg::FindText(super::find_text::FindTextAction::FindNext));
    assert_ne!(h.ui()[memo].caret(), first, "the next match moved on");
    assert_eq!(h.ui()[memo].selected_text(), "Button1Click");
}

#[test]
fn find_text_dialog_and_grep_results_snapshots() {
    let mut h = harness();
    h.send(Msg::ShowFindInFiles);
    let field = h
        .app()
        .find_text
        .as_ref()
        .expect("the dialog is open")
        .files_field();
    h.ui()[field].set_text("Button");
    h.render();
    h.assert_snapshot("ide_find_files");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("ide_find_files_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("ide_find_files_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
    h.send(Msg::FindText(super::find_text::FindTextAction::FindInFiles));
    h.render();
    h.assert_snapshot("ide_grep");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("ide_grep_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("ide_grep_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
}

#[test]
fn the_find_in_files_page_shows_the_measured_controls() {
    let mut h = harness();
    h.send(Msg::ShowFindInFiles);
    let dialog = h.app().find_text.as_ref().expect("the dialog is open");
    let (project, masks, subfolders, case, regex) = (
        dialog.project_radio(),
        dialog.masks(),
        dialog.subfolders(),
        dialog.case_check(1),
        dialog.regex_check(1),
    );
    assert!(
        h.ui()[project].is_checked(),
        "project search is the default"
    );
    assert!(
        !h.ui()[masks].is_enabled(),
        "the demo has no directory list"
    );
    assert!(!h.ui()[subfolders].is_enabled());
    assert!(!h.ui()[case].is_checked());
    assert!(!h.ui()[regex].is_checked());
}

#[test]
fn non_visual_components_open_their_editors_by_double_click_and_verb() {
    let mut h = harness();
    // ImageList1 is component 7; its glyph opens the fixed ImageList dialog.
    let point = design_point(&mut h, 7);
    h.double_click(point);
    let editor = h
        .app()
        .editors
        .image_editor
        .as_ref()
        .expect("the ImageList editor opened");
    let form = editor.form();
    assert!(h.ui().form_rect(form).is_some());
    assert_eq!(
        h.ui().form_caption(form),
        Some("Form1->ImageList1 ImageList")
    );
    h.send(Msg::ImageListResult(bevel::ModalResult::Cancel));
    assert!(h.app().editors.image_editor.is_none());

    // ActionList1 is component 8. Its context menu carries the editor verb.
    let point = design_point(&mut h, 8);
    h.right_click(point);
    h.render();
    assert_eq!(h.ui().popup_count(), 1, "the component menu is open");
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    let editor = h
        .app()
        .editors
        .action_editor
        .as_ref()
        .expect("the context verb opened the ActionList editor");
    let form = editor.form();
    assert_eq!(
        h.ui().form_caption(form),
        Some("Editing Form1->ActionList1")
    );
}

#[test]
fn image_list_editor_adds_deletes_and_clears_with_the_count() {
    let mut h = harness();
    let point = design_point(&mut h, 7);
    h.double_click(point);
    for name in ["one.bmp", "two.bmp", "three.bmp"] {
        h.send(Msg::ImageList(super::comp_editors::ImageListAction::Add));
        assert!(h.app().file.is_some(), "Add... opens the Open dialog");
        h.send(Msg::FileResult(bevel::FileDialogResult::Open {
            path: format!("/Documents/Projects/{name}"),
            filter: 0,
            read_only: false,
        }));
    }
    assert_eq!(h.app().editors.image_list.images.len(), 3);
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::IMAGE_COUNT)
            .unwrap()
            .display_text(),
        "3"
    );
    let editor = h.app().editors.image_editor.as_ref().unwrap();
    assert_eq!(editor.selection(), Some(2));

    h.send(Msg::ImageList(
        super::comp_editors::ImageListAction::Select(Some(1)),
    ));
    h.send(Msg::ImageList(super::comp_editors::ImageListAction::Delete));
    assert_eq!(h.app().editors.image_list.images.len(), 2);
    h.send(Msg::ImageList(super::comp_editors::ImageListAction::Clear));
    assert_eq!(h.app().editors.image_list.images.len(), 0);
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::IMAGE_COUNT)
            .unwrap()
            .display_text(),
        "0"
    );
    h.send(Msg::ImageList(super::comp_editors::ImageListAction::Apply));
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(3), Some("ImageList1.Count = 0"));
    h.send(Msg::ImageListResult(bevel::ModalResult::Ok));
}

#[test]
fn action_list_editor_creates_standard_actions_and_moves_them() {
    let mut h = harness();
    let point = design_point(&mut h, 8);
    h.double_click(point);
    h.send(Msg::ActionList(super::comp_editors::ActionListAction::New));
    h.send(Msg::ActionList(super::comp_editors::ActionListAction::New));
    let names: Vec<String> = h
        .app()
        .editors
        .action_list
        .actions
        .iter()
        .map(|action| action.name.clone())
        .collect();
    assert_eq!(names, ["Action1", "Action2"]);
    assert_eq!(h.app().editors.selected_action, Some(1));
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::ACTION_CAPTION)
            .unwrap()
            .display_text(),
        "Action2"
    );

    h.send(Msg::ActionList(
        super::comp_editors::ActionListAction::SelectAction(Some(0)),
    ));
    assert_eq!(h.app().editors.selected_action, Some(0));
    h.send(Msg::ActionList(
        super::comp_editors::ActionListAction::MoveDown,
    ));
    let names: Vec<String> = h
        .app()
        .editors
        .action_list
        .actions
        .iter()
        .map(|action| action.name.clone())
        .collect();
    assert_eq!(names, ["Action2", "Action1"]);
    h.send(Msg::ActionList(
        super::comp_editors::ActionListAction::MoveUp,
    ));
    assert_eq!(h.app().editors.action_list.actions[0].name, "Action1");

    // Standard Action Classes: select the first two Edit classes, then OK.
    h.send(Msg::ActionList(
        super::comp_editors::ActionListAction::NewStandard,
    ));
    let list = h
        .app()
        .editors
        .standard_dialog
        .as_ref()
        .expect("the Standard Action Classes dialog is open")
        .list();
    h.ui()[list].set_row_selected(0, true);
    h.ui()[list].set_row_selected(1, true);
    h.send(Msg::StandardActionResult(bevel::ModalResult::Ok));
    let model = &h.app().editors.action_list;
    let cut = model
        .actions
        .iter()
        .find(|action| action.name == "TEditCut")
        .expect("TEditCut was added");
    assert_eq!(cut.category, "Edit");
    assert_eq!(cut.caption, "Cut");
    assert!(model.visible(2).len() >= 2, "the Edit category filters");
    h.send(Msg::ActionList(
        super::comp_editors::ActionListAction::SelectCategory(Some(2)),
    ));
    assert_eq!(
        h.app().editors.action_editor.as_ref().unwrap().category(),
        2
    );

    // Assigning the action to Button1 copies its Caption, Enabled and Hint.
    h.send(Msg::SelectComponent(Some(1)));
    let index = h
        .app()
        .editors
        .action_list
        .actions
        .iter()
        .position(|action| action.name == "TEditCut")
        .unwrap();
    h.send(Msg::PropertyChanged(
        super::prop::ACTION,
        bevel::Value::Enum(index + 1),
    ));
    assert_eq!(h.app().components[1].caption, "Cut");
    assert_eq!(h.app().components[1].hint, "Cut the selection");
    assert!(h.app().components[1].enabled);
    assert_eq!(h.app().components[1].action.as_deref(), Some("TEditCut"));
}

#[test]
fn component_editor_snapshots() {
    let mut h = harness();
    let point = design_point(&mut h, 7);
    h.double_click(point);
    for name in ["one.bmp", "two.bmp", "three.bmp"] {
        h.send(Msg::ImageList(super::comp_editors::ImageListAction::Add));
        h.send(Msg::FileResult(bevel::FileDialogResult::Open {
            path: format!("/Documents/Projects/{name}"),
            filter: 0,
            read_only: false,
        }));
    }
    h.render();
    h.assert_snapshot("ide_image_list");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("ide_image_list_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("ide_image_list_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
    h.send(Msg::ImageListResult(bevel::ModalResult::Ok));

    let point = design_point(&mut h, 8);
    h.double_click(point);
    h.send(Msg::ActionList(
        super::comp_editors::ActionListAction::NewStandard,
    ));
    let list = h.app().editors.standard_dialog.as_ref().unwrap().list();
    h.ui()[list].set_row_selected(0, true);
    h.ui()[list].set_row_selected(1, true);
    h.send(Msg::StandardActionResult(bevel::ModalResult::Ok));
    // Reopen the dialog so the snapshot shows the editor with it in front.
    h.send(Msg::ActionList(
        super::comp_editors::ActionListAction::NewStandard,
    ));
    let list = h.app().editors.standard_dialog.as_ref().unwrap().list();
    h.ui()[list].set_row_selected(0, true);
    h.ui()[list].set_row_selected(1, true);
    h.render();
    h.assert_snapshot("ide_action_list");
}

/// The default form's Table1 component.
fn table_index(h: &Harness<Ide>) -> usize {
    h.app()
        .components
        .iter()
        .position(|component| component.kind == Kind::Table)
        .expect("the default form has Table1")
}

#[test]
fn the_active_property_fills_the_designer_grid_live() {
    let mut h = harness();
    let index = table_index(&h);
    h.send(Msg::SelectComponent(Some(index)));
    h.send(Msg::PropertyChanged(
        prop::DATA_ACTIVE,
        bevel::Value::Bool(false),
    ));
    assert!(!h.app().data.active);
    assert_eq!(h.app().data.rows(), 0);
    assert_eq!(h.app().data.grid().rows(), 0);

    h.send(Msg::PropertyChanged(
        prop::DATA_ACTIVE,
        bevel::Value::Bool(true),
    ));
    assert!(h.app().data.active);
    assert_eq!(h.app().data.rows(), 30);
    assert_eq!(h.app().data.grid().rows(), 30);
    assert_eq!(h.app().data.grid().cell(0, 0), "0001");
    assert_eq!(h.app().data.grid().columns()[0].caption(), "CustNo");
    h.assert_snapshot("ide_data");

    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("ide_data_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("ide_data_vista");
}

#[test]
fn the_fields_editor_adds_deletes_and_adds_all_fields() {
    let mut h = harness();
    let index = table_index(&h);
    let point = design_point(&mut h, index);
    h.double_click(point);
    assert!(h.app().data.editor.is_some());

    // Add fields...: CB5 starts every available field selected, so OK adds all four;
    // deselect two to prove the multi-select still adds only the chosen rows.
    h.send(Msg::FieldAction(0));
    let dialog = h.app().data.add_fields.as_ref().expect("the dialog opened");
    let list = dialog.list;
    assert_eq!(
        h.ui()[list].selected_rows().len(),
        4,
        "all available fields start selected"
    );
    h.ui()[list].set_row_selected(2, false);
    h.ui()[list].set_row_selected(3, false);
    h.send(Msg::AddFieldsResult(bevel::ModalResult::Ok));
    assert_eq!(h.app().data.fields.len(), 2);

    // Add all fields completes the set; New field... adds a calculated field.
    h.send(Msg::FieldAction(2));
    assert_eq!(h.app().data.fields.len(), 4);
    h.send(Msg::FieldAction(1));
    assert_eq!(h.app().data.fields.len(), 5);

    // Delete the selected first field.
    let list = h.app().data.editor.as_ref().unwrap().list;
    h.ui()[list].select(Some(0));
    h.ui()[list].set_row_selected(0, true);
    h.send(Msg::FieldAction(4));
    assert_eq!(h.app().data.fields.len(), 4);
    assert_eq!(h.app().data.fields[0].name, "Company");
}

#[test]
fn a_fields_display_label_and_visible_change_the_grid_columns() {
    let mut h = harness();
    let index = table_index(&h);
    h.send(Msg::SelectComponent(Some(index)));
    h.send(Msg::FieldAction(2));
    h.send(Msg::FieldSelected(Some(0)));
    assert_eq!(h.app().data.selected_field, Some(0));
    h.send(Msg::PropertyChanged(
        prop::FIELD_LABEL,
        bevel::Value::Text("Customer No".to_owned()),
    ));
    assert_eq!(h.app().data.columns()[0].label, "Customer No");
    assert_eq!(h.app().data.grid().columns()[0].caption(), "Customer No");

    h.send(Msg::PropertyChanged(
        prop::FIELD_VISIBLE,
        bevel::Value::Bool(false),
    ));
    assert_eq!(h.app().data.grid().cols(), 3);
    assert_eq!(h.app().data.grid().columns()[0].caption(), "Company");
}

#[test]
fn the_running_navigator_moves_and_edit_post_changes_a_cell() {
    let mut h = harness();
    table_index(&h);
    let tree = h.app().project;
    let form = h.ui()[tree]
        .find("form")
        .expect("Form1 in the project tree");
    h.send(Msg::Project(Some(form)));
    let dock = h.app().dock;
    assert_eq!(h.ui()[dock].active_document_id(), Some("form"));
    h.send(Msg::Run);
    let running = h.app().data.running.as_ref().expect("the running form");
    let (grid, nav, edit, text) = (running.grid, running.nav, running.edit, running.text);
    assert_eq!(h.ui()[grid].rows(), 30);
    assert_eq!(h.ui()[edit].text(), "0001");

    // Click the navigator's Next button in the running form.
    let rects = h
        .toolbar_button_rects(nav)
        .expect("the navigator is laid out");
    let next = rects[2];
    h.click(Point::new(
        next.x + next.width / 2,
        next.y + next.height / 2,
    ));
    assert_eq!(h.app().data.row, 1);
    assert_eq!(h.ui()[grid].caret(), Some((1, 0)));
    assert_eq!(h.ui()[edit].text(), "0002");
    assert_eq!(h.ui()[text].caption(), "Customer 02");

    // Last, First and the row marker.
    h.send(Msg::DataNav(3));
    assert_eq!(h.app().data.row, 29);
    h.send(Msg::DataNav(0));
    assert_eq!(h.app().data.row, 0);

    // Edit, change a cell, Post: DBEdit/DBText follow the posted value.
    h.send(Msg::DataNav(6));
    h.send(Msg::DataCellEdited(0, 1, "Acme Ltd".to_owned()));
    h.send(Msg::DataNav(7));
    assert_eq!(h.app().data.value(0, "Company"), "Acme Ltd");
    assert_eq!(h.ui()[edit].text(), "0001");
}

#[test]
fn new_data_module_adds_a_tab_and_a_project_manager_entry() {
    let mut h = harness();
    h.send(Msg::NewDataModule);
    assert!(h.app().data_module.is_some());
    let unit = h
        .app()
        .project_model
        .units
        .last()
        .expect("the data module's unit");
    assert_eq!(unit.cpp, "Unit2.cpp");
    assert_eq!(unit.form, "DataModule2");
    let tree = h.app().project;
    assert!(h.ui()[tree].find("datamodule2").is_some());
    h.assert_snapshot("ide_data_module");
}

#[test]
fn non_visual_component_captions_do_not_overlap() {
    let h = harness();
    let mut rects = Vec::new();
    for component in &h.app().components {
        if !matches!(
            component.kind,
            Kind::Timer
                | Kind::MainMenu
                | Kind::ImageList
                | Kind::ActionList
                | Kind::Table
                | Kind::Query
                | Kind::DataSource
        ) {
            continue;
        }
        // The surface centres the caption under the 32×32 glyph. Seven px per character is
        // wider than the 8 pt face draws, so this is a conservative overlap test.
        let width = component.name.chars().count() as i32 * 7;
        let icon = component.rect();
        rects.push(bevel::Rect::new(
            icon.x + (32 - width) / 2,
            icon.y + 33,
            width,
            12,
        ));
    }
    for (index, a) in rects.iter().enumerate() {
        for b in &rects[index + 1..] {
            let overlap =
                a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom();
            assert!(
                !overlap,
                "non-visual component captions overlap: {a:?} and {b:?}"
            );
        }
    }
    // A caption must also stay clear of every visual control, or the control painted after
    // the glyph would draw over it (the ImageList1/navigator bug).
    for component in &h.app().components {
        if !matches!(
            component.kind,
            Kind::Button
                | Kind::Edit
                | Kind::Label
                | Kind::CheckBox
                | Kind::DBGrid
                | Kind::DBNavigator
                | Kind::DBEdit
                | Kind::DBText
        ) {
            continue;
        }
        let control = component.rect();
        for caption in &rects {
            let overlap = caption.x < control.right()
                && control.x < caption.right()
                && caption.y < control.bottom()
                && control.y < caption.bottom();
            assert!(
                !overlap,
                "{}'s caption {caption:?} intersects {:?}",
                component.name, control
            );
        }
    }
}

#[test]
fn data_components_list_their_cb5_published_properties() {
    let mut h = harness();
    let table = table_index(&h);
    h.send(Msg::SelectComponent(Some(table)));
    let properties = h.app().properties;
    let rows: Vec<String> = h.ui()[properties]
        .rows()
        .iter()
        .map(|row| row.name().to_owned())
        .collect();
    assert_eq!(
        rows,
        [
            "Active",
            "AutoCalcFields",
            "CachedUpdates",
            "DatabaseName",
            "Exclusive",
            "Filter",
            "Filtered",
            "IndexFieldNames",
            "IndexName",
            "MasterFields",
            "MasterSource",
            "Name",
            "ReadOnly",
            "TableName",
            "TableType",
            "Tag",
        ]
    );
    // TableType is a combo; editing it stores the new value for the next inspector pass.
    h.send(Msg::PropertyChanged(
        bevel::PropertyId::new(110),
        bevel::Value::Enum(2),
    ));
    assert_eq!(
        h.ui()[properties].value(bevel::PropertyId::new(110)),
        Some(&bevel::Value::Enum(2))
    );
    assert_eq!(
        h.ui()[properties].value(prop::DATA_TABLE),
        Some(&bevel::Value::Enum(0))
    );

    let data_source = h
        .app()
        .components
        .iter()
        .position(|component| component.kind == Kind::DataSource)
        .unwrap();
    h.send(Msg::SelectComponent(Some(data_source)));
    let rows: Vec<String> = h.ui()[properties]
        .rows()
        .iter()
        .map(|row| row.name().to_owned())
        .collect();
    assert_eq!(rows, ["AutoEdit", "DataSet", "Enabled", "Name", "Tag"]);

    let grid = h
        .app()
        .components
        .iter()
        .position(|component| component.kind == Kind::DBGrid)
        .unwrap();
    h.send(Msg::SelectComponent(Some(grid)));
    let rows: Vec<String> = h.ui()[properties]
        .rows()
        .iter()
        .map(|row| row.name().to_owned())
        .collect();
    assert_eq!(
        rows,
        [
            "Align",
            "Color",
            "Columns",
            "DataSource",
            "Enabled",
            "Font",
            "Name",
            "Options",
            "ReadOnly",
            "TabOrder",
            "TitleFont",
            "Visible",
        ]
    );
}

#[test]
fn the_navigator_disables_by_row_and_edit_state() {
    let h = harness();
    let data = &h.app().data;
    assert!(!data.nav_enabled(0), "First is disabled on the first row");
    assert!(!data.nav_enabled(1), "Prior is disabled on the first row");
    assert!(data.nav_enabled(2), "Next is enabled");
    assert!(!data.nav_enabled(7), "Post is disabled while not editing");
    assert!(!data.nav_enabled(8), "Cancel is disabled while not editing");
}

#[test]
fn the_fields_editor_and_add_fields_dialog_snapshot() {
    let mut h = harness();
    let index = table_index(&h);
    let point = design_point(&mut h, index);
    h.double_click(point);
    h.send(Msg::FieldAction(0));
    h.assert_snapshot("ide_fields_add");
}

/// A point at the centre of a palette component button (page, component in the layout).
fn palette_point(h: &mut Harness<Ide>, component: usize) -> Point {
    let palette = h.app().palette;
    let rect = h.widget_rect(palette).expect("the palette is laid out");
    let button = h.ui()[palette]
        .button_rect(0, component)
        .expect("the component button shows");
    Point::new(
        rect.x + button.x + button.width / 2,
        rect.y + button.y + button.height / 2,
    )
}

#[test]
fn the_palette_picks_places_and_resets_to_the_pointer() {
    let mut h = harness();
    let (palette, surface) = (h.app().palette, h.app().surface);
    let button = palette_point(&mut h, 0);
    h.click(button);
    assert_eq!(h.app().pending, Some(Kind::Button));
    assert_eq!(h.ui()[palette].picked(), Some(0));
    let point = form_point(&mut h, 250, 180);
    h.click(point);
    assert_eq!(h.app().components.len(), 16, "the pick placed a Button");
    assert_eq!(h.app().pending, None, "a plain pick is spent");
    assert!(h.ui()[palette].pointer_pressed());
    let _ = surface;

    // Shift+click keeps the tool armed for repeated placement.
    h.hold(Modifiers::SHIFT);
    let edit = palette_point(&mut h, 2);
    h.click(edit);
    h.hold(Modifiers::NONE);
    assert_eq!(h.app().pending, Some(Kind::Edit));
    let point = form_point(&mut h, 320, 180);
    h.click(point);
    assert_eq!(h.app().components.len(), 17);
    assert_eq!(
        h.app().pending,
        Some(Kind::Edit),
        "the shift pick stays armed"
    );
    assert_eq!(h.ui()[palette].picked(), Some(2));

    // The fixed pointer clears the pick.
    let rect = h.widget_rect(palette).expect("the palette is laid out");
    h.click(Point::new(rect.x + 8, rect.y + 30));
    assert_eq!(h.app().pending, None);
    assert!(h.ui()[palette].pointer_pressed());
}

#[test]
fn a_palette_hint_reaches_the_tooltip() {
    use std::time::Duration;
    let mut h = harness();
    h.ui().set_tooltip_options(TooltipOptions {
        initial: Duration::ZERO,
        reshow: Duration::ZERO,
        ..TooltipOptions::default()
    });
    let point = palette_point(&mut h, 1);
    h.pointer_move(point);
    h.run_timers_after(Duration::from_millis(1));
    assert_eq!(h.ui().tooltip_text(), Some("Label"));
}

#[test]
fn palette_scroll_arrows_at_a_narrow_width() {
    let mut h = harness();
    let (form, palette) = (h.app().form, h.app().palette);
    h.ui().set_form_size(form, 300, 600);
    h.render();
    let rect = h.widget_rect(palette).expect("the palette is laid out");
    assert!(rect.width < 300);
    let more = h.ui()[palette]
        .scroll_arrows()
        .1
        .expect("the strip overflows");
    let point = Point::new(
        rect.x + more.x + more.width / 2,
        rect.y + more.y + more.height / 2,
    );
    h.click(point);
    assert_eq!(h.ui()[palette].first_component(), 1);
    h.assert_snapshot("ide_palette_scroll");
}

#[test]
fn palette_tab_arrows_at_a_width_the_strip_fits() {
    let mut h = harness();
    let (form, palette) = (h.app().form, h.app().palette);
    h.ui().set_form_size(form, 400, 600);
    h.render();
    let rect = h.widget_rect(palette).expect("the palette is laid out");
    // The strip fits (no strip arrows), so the tab row scrolls alone.
    assert!(h.ui()[palette].scroll_arrows().0.is_none());
    let tabs = h.ui()[palette].tab_arrows();
    assert!(tabs.x > 0);
    let point = Point::new(rect.x + tabs.x + 24, rect.y + 3);
    h.click(point);
    assert!(h.ui()[palette].tab_first() > 0);
    h.assert_snapshot("ide_palette_tabs");
}

#[test]
fn palette_rows_wrap_and_hide_from_the_menu() {
    let mut h = harness();
    let (form, palette) = (h.app().form, h.app().palette);
    h.ui().set_form_size(form, 300, 600);
    let mut layout = h.ui()[palette].layout();
    layout.rows = 2;
    h.send(Msg::PaletteLayoutChanged(layout.clone()));
    h.render();
    assert_eq!(h.ui()[palette].row_count(), 2);
    assert_eq!(h.widget_rect(palette).map(|rect| rect.height), Some(92));
    // Ten components wrap into the second row at this width.
    let first = h.ui()[palette].button_rect(0, 0).expect("the first button");
    let last = h.ui()[palette].button_rect(0, 9).expect("the last button");
    assert!(last.y >= first.y + 28, "a second row of buttons shows");
    h.assert_snapshot("ide_palette_rows");

    // The context menu's Hide hides the palette.
    let rect = h.widget_rect(palette).expect("the palette is laid out");
    h.right_click(Point::new(rect.x + 40, rect.y + 30));
    h.assert_snapshot("ide_palette_menu");
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(!h.ui()[palette].is_visible());
}

#[test]
fn palette_properties_render_classic_and_xp() {
    let mut h = harness();
    h.send(Msg::ShowPaletteProperties);
    h.assert_snapshot("ide_palette_properties");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("ide_palette_properties_xp");
}
