//! Bevel Workbench through the harness: the default frame in every theme, designer
//! selection and the Properties grid, the Start Page and Solution Explorer, the Task List's
//! jump, the build timer's Output log, sorting, and the View/Window layout commands.

use bevel::{DockSide, Key, Modifiers, Point, PropertyKind, TooltipOptions, testing::Harness};

use super::{
    ClassSort, Msg, Severity, ThemeChoice, WINDOW, Workbench,
    dynamic_help::HelpMsg,
    dynamic_help::HelpWindow,
    layout_tools, line_of, line_offset, outline,
    solution::{ProjectCommand as SolutionCommand, ReferenceAction},
};
use std::time::Duration;

fn harness() -> Harness<Workbench> {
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

/// A point in the designer at the centre of component `index`.
fn design_point(h: &mut Harness<Workbench>, index: usize) -> Point {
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
fn form_point(h: &mut Harness<Workbench>, x: i32, y: i32) -> Point {
    let handle = h.app().surface;
    let surface = h.widget_rect(handle).expect("the designer is laid out");
    let origin = h.ui()[handle].form_client_origin();
    Point::new(surface.x + origin.x + x, surface.y + origin.y + y)
}

/// A point in the designed form's frame client, where the menu bar and its panels are.
fn menu_point(h: &mut Harness<Workbench>, x: i32, y: i32) -> Point {
    let handle = h.app().surface;
    let surface = h.widget_rect(handle).expect("the designer is laid out");
    let origin = h.ui()[handle].form_client_rect().origin();
    Point::new(surface.x + origin.x + x, surface.y + origin.y + y)
}

#[test]
fn renders_in_every_theme() {
    let mut h = harness();
    let classic = h.render();
    h.assert_snapshot("workbench");

    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("workbench_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("workbench_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
    assert_eq!(classic, h.render(), "Classic comes back pixel for pixel");
}

/// Makes the designer the active document, so its canvas and the Layout toolbar are shown.
fn show_designer(h: &mut Harness<Workbench>) {
    let designer = h.app().designer_doc;
    h.ui().activate_panel(designer);
    h.send(Msg::DockActivate("designer".to_owned()));
    h.render();
}

#[test]
fn clicking_a_control_selects_it_and_fills_the_properties_window() {
    let mut h = harness();
    show_designer(&mut h);
    let point = design_point(&mut h, 1);
    h.click(point);

    let (box_handle, properties) = (h.app().object_box, h.app().properties);
    assert_eq!(h.app().selected, 1);
    assert_eq!(h.ui()[box_handle].selection(), Some(1));
    assert_eq!(h.ui()[properties].selected(), Some(super::prop::NAME));
    assert_eq!(
        h.ui()[properties].value(super::prop::NAME),
        Some(&bevel::Value::Text("button1".to_owned()))
    );
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::TEXT)
            .unwrap()
            .display_text(),
        "button1"
    );
    // The description pane follows the selected property.
    h.ui()[properties].select(super::prop::TEXT);
    assert_eq!(
        h.ui()[properties].selected_description(),
        Some("The text associated with the object.")
    );
    h.assert_snapshot("workbench_selected");
}

#[test]
fn editing_a_property_updates_the_control_and_the_grid() {
    let mut h = harness();
    show_designer(&mut h);
    let point = design_point(&mut h, 1);
    h.click(point);
    let properties = h.app().properties;
    h.ui()[properties].select(super::prop::TEXT);
    h.focus_widget(properties);
    // Enter opens the inline editor with the text selected; typing replaces it.
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("Start");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().components[1].text, "Start");
    assert_eq!(
        h.ui()[properties].value(super::prop::TEXT),
        Some(&bevel::Value::Text("Start".to_owned()))
    );
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(0), Some("button1.Text = Start"));
}

#[test]
fn the_start_page_opens_the_designer() {
    let mut h = harness();
    let (start, outer) = (h.app().start, h.app().outer);
    let rect = h.widget_rect(start).expect("the Start Page is laid out");
    // The first recent-project row, in Start Page coordinates.
    h.click(Point::new(rect.x + 220, rect.y + 207));
    assert_eq!(h.ui()[outer].active_document_id(), Some("designer"));
    assert_eq!(h.app().selected, 0);
}

#[test]
fn the_solution_tree_switches_documents_and_properties() {
    let mut h = harness();
    let solution = h.app().solution;
    let outer = h.app().outer;
    let designer = h.ui()[solution]
        .find("form1")
        .expect("the tree has Form1.cs");
    h.send(Msg::Project(Some(designer)));
    assert_eq!(h.ui()[outer].active_document_id(), Some("designer"));
    assert_eq!(h.app().selected, 0);

    let code = h.ui()[solution]
        .find("assembly")
        .expect("the tree has AssemblyInfo.cs");
    h.send(Msg::Project(Some(code)));
    assert_eq!(h.ui()[outer].active_document_id(), Some("code"));

    let project = h.ui()[solution].find("project").expect("the project node");
    h.ui()[solution].select(Some(project));
    h.send(Msg::Project(Some(project)));
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(0), Some("Solution Explorer"));
}

#[test]
fn show_all_files_reveals_dimmed_hidden_entries() {
    let mut h = harness();
    let solution = h.app().solution;
    assert!(h.ui()[solution].find("resx").is_none(), "resx is hidden");
    assert!(h.ui()[solution].find("bin").is_none());
    h.send(Msg::ShowAllFiles);
    let resx = h.ui()[solution].find("resx").expect("resx is shown");
    assert!(h.ui()[solution].is_dimmed(resx));
    let bin = h.ui()[solution].find("bin").expect("bin is shown");
    let obj = h.ui()[solution].find("obj").expect("obj is shown");
    assert!(h.ui()[solution].is_dimmed(bin) && h.ui()[solution].is_dimmed(obj));
    let status = h.app().status;
    assert_eq!(
        h.ui()[status].text(0),
        Some("Show All Files: hidden files are listed")
    );
    h.assert_snapshot("workbench_show_all_files");
    h.send(Msg::ShowAllFiles);
    assert!(h.ui()[solution].find("resx").is_none());
    assert!(h.ui()[solution].find("bin").is_none());
}

#[test]
fn solution_renames_in_place_with_enter_and_escape() {
    let mut h = harness();
    let (solution, panel) = (h.app().solution, h.app().solution_panel);
    h.ui().activate_panel(panel);
    h.render();
    let form1 = h.ui()[solution].find("form1").unwrap();
    h.ui()[solution].select(Some(form1));
    h.focus_widget(solution);
    h.press_key(Key::F(2), Modifiers::NONE);
    assert_eq!(h.ui()[solution].editing(), Some(form1));
    h.type_text("MainForm.cs");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().solution_model.files[0].name, "MainForm.cs");
    let form1 = h.ui()[solution].find("form1").unwrap();
    assert_eq!(h.ui()[solution].caption(form1), Some("MainForm.cs"));

    // Esc cancels a rename.
    h.press_key(Key::F(2), Modifiers::NONE);
    h.type_text("Discarded.cs");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app().solution_model.files[0].name, "MainForm.cs");
}

#[test]
fn solution_context_commands_change_model_tree_and_tabs() {
    let mut h = harness();
    let (solution, outer) = (h.app().solution, h.app().outer);
    h.send(Msg::ProjectMenu(
        SolutionCommand::ViewCode,
        "form1".to_owned(),
    ));
    assert_eq!(h.ui()[outer].active_document_id(), Some("code"));
    h.send(Msg::ProjectMenu(
        SolutionCommand::ViewDesigner,
        "form1".to_owned(),
    ));
    assert_eq!(h.ui()[outer].active_document_id(), Some("designer"));
    h.send(Msg::ProjectMenu(
        SolutionCommand::Open,
        "assembly".to_owned(),
    ));
    assert_eq!(h.ui()[outer].active_document_id(), Some("code"));

    // Properties on a file switches the Properties window to its four rows.
    h.send(Msg::ProjectMenu(
        SolutionCommand::Properties,
        "assembly".to_owned(),
    ));
    assert_eq!(h.app().property_file.as_deref(), Some("assembly"));
    let properties = h.app().properties;
    let action = h.ui()[properties]
        .row_by_id(super::prop::FILE_ACTION)
        .expect("Build Action row");
    assert_eq!(action.display_text(), "Compile");
    let path = h.ui()[properties]
        .row_by_id(super::prop::FILE_PATH)
        .expect("Full Path row");
    assert!(path.display_text().ends_with("AssemblyInfo.cs"));

    // Add → New Folder and Add Reference create model entries and tree nodes.
    h.send(Msg::ProjectMenu(
        SolutionCommand::Add(2),
        "project".to_owned(),
    ));
    assert!(h.ui()[solution].find("folder1").is_some());
    assert_eq!(h.app().solution_model.folders[0].name, "New Folder 1");
    h.send(Msg::ProjectMenu(
        SolutionCommand::SetStartup,
        "project".to_owned(),
    ));
    assert_eq!(h.app().solution_model.startup, "BevelApp1");

    // Exclude and Delete take files out of the project.
    h.send(Msg::ProjectMenu(
        SolutionCommand::Exclude,
        "assembly".to_owned(),
    ));
    assert!(h.ui()[solution].find("assembly").is_none());
    assert!(
        h.app()
            .solution_model
            .files
            .iter()
            .any(|file| file.key == "assembly" && file.excluded)
    );
    h.send(Msg::ProjectMenu(
        SolutionCommand::Delete,
        "config".to_owned(),
    ));
    assert!(h.ui()[solution].find("config").is_none());
    assert!(
        h.app()
            .solution_model
            .files
            .iter()
            .all(|file| file.key != "config")
    );

    // Remove the project's entries; Refresh rebuilds the tree from the model.
    h.send(Msg::ProjectMenu(
        SolutionCommand::Remove,
        "project".to_owned(),
    ));
    assert!(h.app().solution_model.files.is_empty());
    h.send(Msg::ProjectMenu(
        SolutionCommand::Refresh,
        "project".to_owned(),
    ));
    assert!(h.ui()[solution].find("form1").is_none());
}

#[test]
fn add_reference_dialog_lists_tabs_and_updates_the_references_node() {
    let mut h = harness();
    h.send(Msg::ProjectMenu(
        SolutionCommand::AddReference,
        "project".to_owned(),
    ));
    h.render();
    let (pages, list, selected) = {
        let dialog = h
            .app()
            .reference_dialog
            .as_ref()
            .expect("the dialog is open");
        (dialog.pages(), dialog.list(0), dialog.selected_list())
    };
    assert_eq!(h.ui()[pages].active_page(), 0);
    assert_eq!(h.ui()[list].columns().len(), 3);
    // The .NET tab's System.Windows.Forms and System.Xml rows are both highlighted.
    h.ui()[list].set_row_selected(3, true);
    h.ui()[list].set_row_selected(4, true);
    h.send(Msg::Reference(ReferenceAction::Select));
    assert_eq!(h.ui()[selected].len(), 2);
    assert_eq!(h.ui()[selected].columns().len(), 3);
    assert_eq!(h.ui()[selected].item(0).caption(), "System.Windows.Forms");
    assert_eq!(h.ui()[selected].item(0).text(1), ".NET Assembly");
    assert_eq!(h.ui()[selected].item(0).text(2), "Framework");
    h.assert_snapshot("workbench_add_reference");
    // Remove the first selected component; OK keeps the remaining one.
    h.ui()[selected].select(Some(0));
    h.send(Msg::Reference(ReferenceAction::Remove));
    assert_eq!(h.ui()[selected].len(), 1);
    assert_eq!(h.ui()[selected].item(0).caption(), "System.Xml");
    h.send(Msg::ReferenceResult(bevel::ModalResult::Ok));
    h.render();
    assert!(h.app().reference_dialog.is_none());
    let solution = h.app().solution;
    assert!(h.ui()[solution].find("ref-System.Xml").is_some());
    let references = h.ui()[solution].find("references").unwrap();
    assert_eq!(
        h.ui()[solution].children(references).unwrap().len(),
        5,
        "only the remaining selected component was added"
    );
}

#[test]
fn add_reference_dialog_fits_its_contents_in_every_theme() {
    let mut h = harness();
    for theme in [ThemeChoice::Classic, ThemeChoice::Xp, ThemeChoice::Vista] {
        h.send(Msg::Theme(theme));
        h.send(Msg::ProjectMenu(
            SolutionCommand::AddReference,
            "project".to_owned(),
        ));
        h.render();
        let (form, pages, label, lists, selected, controls) = {
            let dialog = h
                .app()
                .reference_dialog
                .as_ref()
                .expect("the dialog is open");
            (
                dialog.form(),
                dialog.pages(),
                dialog.label(),
                [dialog.list(0), dialog.list(1), dialog.list(2)],
                dialog.selected_list(),
                dialog.controls().to_vec(),
            )
        };
        let outer = h.form_rect(form).expect("the dialog is placed");
        let client = super::find_files::client_rect(outer, h.ui().theme());
        let mut rects = vec![
            h.widget_rect(pages).expect("the tabs are laid out"),
            h.widget_rect(label).expect("the label is laid out"),
            h.widget_rect(selected)
                .expect("the selected list is laid out"),
        ];
        for (tab, handle) in lists.into_iter().enumerate() {
            h.ui()[pages].set_active_page(tab);
            h.render();
            rects.push(h.widget_rect(handle).expect("a component list is laid out"));
        }
        for handle in controls {
            rects.push(h.widget_rect(handle).expect("a button is laid out"));
        }
        for rect in &rects {
            assert!(
                rect.x >= client.x
                    && rect.y >= client.y
                    && rect.right() <= client.right()
                    && rect.bottom() <= client.bottom(),
                "{theme:?}: {rect:?} is outside the client {client:?}"
            );
        }
        let bottom = rects.iter().map(|rect| rect.bottom()).max().unwrap();
        assert!(
            client.bottom() - bottom >= 7,
            "{theme:?}: only {} px below the buttons",
            client.bottom() - bottom
        );
        h.send(Msg::ReferenceResult(bevel::ModalResult::Cancel));
    }
}

#[test]
fn add_reference_dialog_renders_in_every_theme() {
    let mut h = harness();
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.send(Msg::ProjectMenu(
        SolutionCommand::AddReference,
        "project".to_owned(),
    ));
    h.render();
    h.assert_snapshot("workbench_add_reference_xp");
    h.send(Msg::ReferenceResult(bevel::ModalResult::Cancel));
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.send(Msg::ProjectMenu(
        SolutionCommand::AddReference,
        "project".to_owned(),
    ));
    h.assert_snapshot("workbench_add_reference_vista");
}

#[test]
fn task_list_activation_jumps_the_code_caret() {
    let mut h = harness();
    let line = line_of("private System.ComponentModel");
    let (outer, code, status) = (h.app().outer, h.app().code, h.app().status);
    h.send(Msg::TaskActivated(0));
    assert_eq!(h.ui()[outer].active_document_id(), Some("code"));
    assert_eq!(h.ui()[code].caret(), line_offset(line));
    let position = format!("Ln {line}, Col 1, Ch 1");
    assert_eq!(h.ui()[status].text(1), Some(position.as_str()));
}

#[test]
fn build_solution_appends_to_the_output_on_a_timer() {
    let mut h = harness();
    let output = h.app().output;
    h.send(Msg::BuildSolution);
    assert_eq!(
        h.ui()[output].lines().last(),
        Some("------ Build started: Project: BevelApp1, Configuration: Debug .NET ------")
    );
    for _ in 0..12 {
        if h.app().build_timer.is_none() {
            break;
        }
        h.run_timers();
    }
    let text = h.ui()[output].text().to_owned();
    assert!(
        text.contains("Build complete -- 0 errors, 0 warnings"),
        "{text}"
    );
    assert!(
        text.contains("Build: 1 succeeded, 0 failed, 0 skipped"),
        "{text}"
    );
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(0), Some("Build succeeded"));
    h.assert_snapshot("workbench_build");
}

#[test]
fn sorting_regroups_the_properties_and_keeps_the_selection() {
    let mut h = harness();
    let properties = h.app().properties;
    let sort_bar = h.app().sort_bar;
    h.ui()[properties].select(super::prop::TEXT);
    h.send(Msg::Sort(false));
    assert!(!h.ui()[sort_bar].is_down(0));
    assert!(h.ui()[sort_bar].is_down(1));
    assert_eq!(
        h.ui()[properties].rows().first().map(|row| row.name()),
        Some("(DataBindings)")
    );
    assert_eq!(h.ui()[properties].selected(), Some(super::prop::TEXT));

    h.send(Msg::Sort(true));
    assert_eq!(
        h.ui()[properties].rows().first().map(|row| row.name()),
        Some("Appearance")
    );
    assert!(matches!(
        h.ui()[properties].rows()[0].kind(),
        PropertyKind::Category
    ));
    assert_eq!(h.ui()[properties].selected(), Some(super::prop::TEXT));
}

#[test]
fn a_category_collapses_and_expands_its_rows() {
    let mut h = harness();
    let properties = h.app().properties;
    let design = h.ui()[properties]
        .rows()
        .iter()
        .find(|row| row.name() == "Design")
        .map(|row| row.property_id())
        .expect("the Design category row");
    assert_eq!(h.ui()[properties].is_expanded(design), Some(true));
    h.ui()[properties].expand(design, false);
    assert_eq!(h.ui()[properties].is_expanded(design), Some(false));
    assert!(h.ui()[properties].row_by_id(super::prop::NAME).is_some());
    h.ui()[properties].expand(design, true);
    assert_eq!(h.ui()[properties].is_expanded(design), Some(true));
}

#[test]
fn view_toggles_close_and_reopen_a_pane() {
    let mut h = harness();
    let (outer, output) = (h.app().outer, h.app().output_panel);
    assert_eq!(h.ui()[outer].is_panel_closed("output"), Some(false));
    h.send(Msg::TogglePane("output"));
    assert_eq!(h.ui()[outer].is_panel_closed("output"), Some(true));
    h.render();
    assert!(h.widget_rect(output).is_none());
    h.send(Msg::TogglePane("output"));
    assert_eq!(h.ui()[outer].is_panel_closed("output"), Some(false));
    h.render();
    assert!(h.widget_rect(output).is_some());
}

#[test]
fn window_reset_layout_restores_the_auto_hidden_left_panes() {
    let mut h = harness();
    let (outer, toolbox) = (h.app().outer, h.app().toolbox_panel);
    assert_eq!(
        h.ui()[outer].panel_state("toolbox"),
        Some(bevel::DockPanelState::AutoHidden)
    );
    h.ui().float(toolbox, bevel::Rect::new(160, 70, 260, 280));
    h.render();
    assert_eq!(
        h.ui()[outer].panel_state("toolbox"),
        Some(bevel::DockPanelState::Floating)
    );
    h.send(Msg::ResetLayout);
    assert_eq!(
        h.ui()[outer].panel_state("toolbox"),
        Some(bevel::DockPanelState::AutoHidden)
    );
    assert_eq!(
        h.ui()[outer].panel_state("server"),
        Some(bevel::DockPanelState::AutoHidden)
    );
    assert_eq!(h.ui()[outer].active_document_id(), Some("start"));
    let groups = h.ui()[outer].layout().groups;
    assert_eq!(
        groups
            .iter()
            .filter(|group| group.side == DockSide::Right)
            .count(),
        2,
        "Reset Layout restores the two right groups"
    );
    assert!(
        groups
            .iter()
            .any(|group| group.side == DockSide::Right && group.weight == 55),
        "the 55/45 split is restored"
    );
}

#[test]
fn the_properties_window_sits_below_the_solution_explorer() {
    let mut h = harness();
    h.render();
    let (solution, properties, host) = (
        h.app().solution_panel,
        h.app().properties_panel,
        h.app().outer,
    );
    let solution_rect = h
        .widget_rect(solution)
        .expect("Solution Explorer is laid out");
    let properties_rect = h.widget_rect(properties).expect("Properties is laid out");
    assert!(
        solution_rect.bottom() < properties_rect.y,
        "the two right groups are stacked"
    );
    assert!(
        properties_rect.y - solution_rect.bottom() <= 30,
        "only the group splitter and the Solution Explorer tab strip separate them"
    );
    assert_eq!(h.ui()[host].panel_side("solution"), Some(DockSide::Right));
    assert_eq!(h.ui()[host].panel_side("properties"), Some(DockSide::Right));
    let ratio = solution_rect.height as f32 / properties_rect.height as f32;
    assert!(
        (1.1..=1.4).contains(&ratio),
        "the groups are roughly 55/45: {ratio}"
    );
}

#[test]
fn the_auto_hidden_strips_leave_the_designer_room() {
    let mut h = harness();
    show_designer(&mut h);
    let surface = h
        .widget_rect(h.app().surface)
        .expect("the designer is laid out");
    let document = h
        .widget_rect(h.app().designer_doc)
        .expect("the designer document is laid out");
    // Both left panes are auto-hidden, so the document area starts at the left strip.
    let outer = h.app().outer;
    let left_strip = h.widget_rect(outer).and_then(|host| {
        h.ui()[outer]
            .auto_hide_rect("toolbox")
            .map(|rect| host.x + rect.x)
    });
    if let Some(strip) = left_strip {
        assert!(surface.x > strip, "the designer starts right of the strip");
    }
    assert!(surface.width > 400, "the form itself is laid out");
    assert!(document.width > 600, "the designer gets the centre");
}

#[test]
fn the_gutter_follows_the_code_page() {
    let mut h = harness();
    let (code, code_doc) = (h.app().code, h.app().code_doc);
    h.ui().activate_panel(code_doc);
    h.render();
    assert_eq!(h.ui()[code].line_height(), 15, "10 pt bevel Mono");
    assert!(
        h.ui()[code].line_numbers_on(),
        "the code pane shows numbers"
    );
    assert!(
        h.ui()[code].gutter_width() > 0,
        "the Memo reserved a gutter column"
    );
    h.focus_widget(code);
    h.press_key(Key::End, command());
    assert!(
        h.ui()[code].first_visible_line() > 0,
        "the end scrolls the page"
    );
    h.render();
    assert!(h.ui()[code].gutter_width() > 0);
}

#[test]
fn the_status_panels_fit_every_theme() {
    let mut h = harness();
    let status = h.app().status;
    assert_eq!(
        h.ui()[status].panel_width_mode(0),
        Some(bevel::PanelWidth::Spring),
        "the message panel springs, with the caret and INS panels fixed at the right"
    );
    let bar = h
        .widget_rect(status)
        .expect("the status bar is laid out")
        .width;
    // Fixed Ln/Col (150) and INS (44) panels plus the two 2 px gaps; the first panel gets
    // the rest.
    let spring = bar - (150 - 2) - (44 - 2) - 4;
    let texts = [
        "Ready",
        "Selected: checkBox1",
        "button1.Text = Start",
        "Theme: Classic",
        "Theme: XP, scheme: Luna Blue",
        "Theme: XP, scheme: Luna Olive Green",
        "Theme: Vista, scheme: Aero Basic",
    ];
    for theme in [
        bevel::Theme::classic(),
        bevel::Theme::xp().expect("XP"),
        bevel::Theme::vista().expect("Vista"),
    ] {
        h.ui().set_theme(theme);
        for text in texts {
            let needed = h.ui().text_size(text, false).width + 8;
            assert!(
                spring >= needed,
                "the {spring}px spring fits {text:?} ({needed}px)"
            );
        }
    }
}

#[test]
fn dragging_moves_the_control_and_undo_restores_it() {
    let mut h = harness();
    show_designer(&mut h);
    let point = design_point(&mut h, 1);
    h.click(point);
    h.drag(point, Point::new(point.x + 16, point.y + 16));
    let left = h.app().components[1].left;
    let top = h.app().components[1].top;
    assert_ne!((left, top), (24, 24), "the drag moved the control");
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties].value(super::prop::X),
        Some(&bevel::Value::Integer(left))
    );
    assert_eq!(
        h.ui()[properties].value(super::prop::Y),
        Some(&bevel::Value::Integer(top))
    );
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(0), Some("Moved button1"));

    h.send(Msg::Undo);
    assert_eq!(
        (h.app().components[1].left, h.app().components[1].top),
        (24, 24)
    );
    assert_eq!(
        h.ui()[properties].value(super::prop::X),
        Some(&bevel::Value::Integer(24))
    );
}

#[test]
fn the_toolbox_places_a_component_and_a_timer_lands_in_the_tray() {
    let mut h = harness();
    show_designer(&mut h);
    let toolbox = h.app().toolbox;
    let button = h.ui()[toolbox].find("button").expect("the Button node");
    h.send(Msg::ToolboxPick(Some(button)));
    let point = form_point(&mut h, 220, 190);
    h.click(point);
    assert_eq!(h.app().components.len(), 8);
    assert_eq!(h.app().components.last().unwrap().name, "button2");
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties].value(super::prop::NAME),
        Some(&bevel::Value::Text("button2".to_owned()))
    );

    // The Timer is a non-visual component, so it goes to the component tray.
    let timer = h.ui()[toolbox].find("timer").expect("the Timer node");
    h.send(Msg::ToolboxPick(Some(timer)));
    let point = form_point(&mut h, 260, 150);
    h.click(point);
    assert_eq!(h.app().components.len(), 9);
    let created = h.app().components.last().unwrap();
    assert_eq!(created.kind, super::Kind::Timer);
    assert_eq!(created.name, "timer2");
    let id = created.id;
    let surface = h.app().surface;
    let tray = h.ui()[surface].tray_rect().expect("the tray is shown");
    let rect = h.ui()[surface]
        .item_rect(bevel::DesignId::new(id))
        .expect("the timer is in the tray");
    assert!(rect.y >= tray.y && rect.bottom() <= tray.bottom());
    assert_eq!(h.app().selected, 8);

    h.send(Msg::Undo);
    assert_eq!(h.app().components.len(), 8);
    h.send(Msg::Redo);
    assert_eq!(h.app().components.len(), 9);
}

#[test]
fn editing_x_in_the_properties_window_moves_the_design_item() {
    let mut h = harness();
    show_designer(&mut h);
    let point = design_point(&mut h, 1);
    h.click(point);
    h.send(Msg::PropertyChanged(
        super::prop::X,
        bevel::Value::Integer(80),
    ));
    assert_eq!(h.app().components[1].left, 80);
    let surface = h.app().surface;
    let origin = h.ui()[surface].form_client_origin();
    let rect = h.ui()[surface]
        .item_rect(bevel::DesignId::new(1))
        .expect("the button item");
    assert_eq!(
        rect.x,
        origin.x + 80,
        "the designer follows the Properties window"
    );
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties].value(super::prop::X),
        Some(&bevel::Value::Integer(80))
    );
}

#[test]
fn the_form_back_color_is_control_and_follows_the_theme() {
    let mut h = harness();
    show_designer(&mut h);
    let properties = h.app().properties;
    let face = h.ui().scheme().button_face;
    assert_eq!(
        h.ui()[properties].value(super::prop::BACK_COLOR),
        Some(&bevel::Value::Color(face)),
        "a new form's BackColor is Control"
    );
    h.send(Msg::Theme(ThemeChoice::Xp));
    let face = h.ui().scheme().button_face;
    assert_eq!(
        h.ui()[properties].value(super::prop::BACK_COLOR),
        Some(&bevel::Value::Color(face)),
        "the default form colour follows the theme"
    );

    let custom = bevel::Color::rgb(0x123456);
    h.send(Msg::PropertyChanged(
        super::prop::BACK_COLOR,
        bevel::Value::Color(custom),
    ));
    let surface = h.app().surface;
    assert_eq!(h.ui()[surface].form_color_value(), Some(custom));
}

#[test]
fn code_completion_lists_csharp_members_and_parameter_info() {
    let mut h = harness();
    let (doc, code) = (h.app().code_doc, h.app().code);
    h.ui().activate_panel(doc);
    h.render();
    h.ui()[code].set_text("this.button1.");
    h.ui()[code].set_caret(13);
    h.focus_widget(code);
    h.press_key(Key::Char(' '), Modifiers::CTRL);
    assert!(
        h.ui()[code].completion_open(),
        "Ctrl+Space lists the members"
    );
    assert_eq!(h.ui()[code].completion_selected(), Some("Text"));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[code].text(), "this.button1.Text");

    h.ui()[code].set_text("");
    h.ui()[code].set_caret(0);
    h.focus_widget(code);
    h.type_text("MessageBox.Show(");
    assert!(h.ui()[code].hint_open(), "`(` shows the parameter info");
    assert_eq!(
        h.ui()[code].hint_overload(),
        Some((0, 3)),
        "three overloads"
    );
}

#[test]
fn typing_marks_the_code_document_dirty_and_save_clears_it() {
    let mut h = harness();
    let (dock, doc, memo) = (h.app().outer, h.app().code_doc, h.app().code);
    h.ui().activate_panel(doc);
    h.render();
    h.ui()[memo].set_text("int x;");
    h.ui()[memo].set_caret(0);
    h.focus_widget(memo);
    h.type_text(" ");
    assert_eq!(h.ui()[dock].is_panel_dirty("code"), Some(true));
    assert_eq!(
        h.ui()[dock].document_caption("code").as_deref(),
        Some("Form1.cs *"),
        "the VS2002 host appends the star"
    );
    h.send(Msg::Save);
    assert_eq!(h.ui()[dock].is_panel_dirty("code"), Some(false));
    assert_eq!(
        h.ui()[dock].document_caption("code").as_deref(),
        Some("Form1.cs")
    );
}

#[test]
fn the_font_and_colour_dialogs_write_the_model_and_the_grid() {
    let mut h = harness();
    show_designer(&mut h);
    let point = design_point(&mut h, 1);
    h.click(point);
    let properties = h.app().properties;
    h.send(Msg::PropertyActivated(super::prop::FONT));
    h.render();
    assert!(h.find::<bevel::FontDialog<Msg>>("Font").is_some());
    let mut choice = bevel::FontChoice::new("Bevel UI Sans", 12);
    choice.bold = true;
    choice.underline = true;
    choice.color = bevel::Color::rgb(0x000080);
    h.send(Msg::FontPicked(choice));
    h.render();
    let c = &h.app().components[1];
    assert_eq!(c.font_name, "Bevel UI Sans");
    assert_eq!(c.font_size, 12);
    assert_eq!(c.font_style, ["Bold", "Underline"]);
    assert_eq!(c.fore_color, bevel::Color::rgb(0x000080));
    assert_eq!(
        h.ui()[properties].value(super::prop::FONT),
        Some(&bevel::Value::Text("Bevel UI Sans, 12pt".to_owned()))
    );

    h.send(Msg::PropertyActivated(super::prop::BACK_COLOR));
    h.render();
    assert!(h.find::<bevel::ColorDialog<Msg>>("Color").is_some());
    h.send(Msg::ColorPicked(bevel::Color::rgb(0x112233)));
    h.render();
    assert_eq!(
        h.app().components[1].back_color,
        bevel::Color::rgb(0x112233)
    );
    assert_eq!(
        h.ui()[properties].value(super::prop::BACK_COLOR),
        Some(&bevel::Value::Color(bevel::Color::rgb(0x112233)))
    );
}

#[test]
fn new_project_dialog_updates_the_path_and_toggles_more() {
    let mut h = harness();
    h.send(Msg::NewProject);
    h.render();
    h.assert_snapshot("workbench_new_project");
    let (mode, name, path, more, extra, templates, toolbar) = {
        let dialog = h.app().new_item.as_ref().expect("the dialog is open");
        (
            dialog.mode,
            dialog.name.expect("the project dialog has a Name box"),
            dialog.path.expect("the project dialog has a path label"),
            dialog.more.expect("the project dialog has a More button"),
            dialog
                .extra_dir
                .expect("the project dialog has the extra row"),
            dialog.templates,
            dialog.toolbar,
        )
    };
    assert_eq!(mode, super::new_project::Mode::Project);

    h.focus_widget(name);
    h.ui()[name].select_all();
    h.type_text("MyApp");
    assert_eq!(
        h.ui()[path].caption(),
        "Project will be created at C:\\Projects\\MyApp"
    );

    assert!(!h.ui()[extra].is_visible());
    h.send(Msg::NewItemAction(
        super::new_project::NewProjectAction::More,
    ));
    h.render();
    assert!(h.ui()[extra].is_visible());
    assert_eq!(h.ui()[more].caption(), "&Less");
    h.assert_snapshot("workbench_new_project_more");

    // The small-icon toolbar button switches the template list, as the real dialog does.
    h.send(Msg::NewItemAction(
        super::new_project::NewProjectAction::Style(bevel::ListViewStyle::SmallIcon),
    ));
    h.render();
    assert_eq!(
        h.ui()[templates].view_style(),
        bevel::ListViewStyle::SmallIcon
    );
    assert!(h.ui()[toolbar].is_down(1));
    h.assert_snapshot("workbench_new_project_small");

    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("workbench_new_project_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("workbench_new_project_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
}

#[test]
fn new_project_keyboard_runs_and_escape_cancels() {
    let mut h = harness();
    h.send(Msg::NewProject);
    h.render();
    let templates = h.app().new_item.as_ref().unwrap().templates;
    h.focus_widget(templates);
    // The first template is selected; Right moves to Class Library, Left returns.
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.ui()[templates].selection(), Some(1));
    h.press_key(Key::Left, Modifiers::NONE);
    assert_eq!(h.ui()[templates].selection(), Some(0));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(h.app().new_item.is_none(), "Enter accepts the template");
    assert_eq!(h.app().created_docs.len(), 1);

    h.send(Msg::NewProject);
    h.render();
    let templates = h.app().new_item.as_ref().unwrap().templates;
    h.focus_widget(templates);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(h.app().new_item.is_none(), "Escape cancels");
    assert_eq!(h.app().created_docs.len(), 1, "cancel creates nothing");
}

#[test]
fn new_project_creates_a_solution_node_and_opens_the_main_file() {
    let mut h = harness();
    h.send(Msg::NewProject);
    h.render();
    let (name, solution) = {
        let dialog = h.app().new_item.as_ref().unwrap();
        (dialog.name.unwrap(), h.app().solution)
    };
    h.focus_widget(name);
    h.ui()[name].select_all();
    h.type_text("MyApp");
    h.send(Msg::NewItemResult(bevel::ModalResult::Ok));
    h.render();

    assert!(h.app().new_item.is_none(), "OK closes the dialog");
    assert_eq!(h.app().created_docs.len(), 1);
    let doc = h.app().created_docs[0];
    assert_eq!(h.ui()[doc].title(), "Form1.cs");
    assert!(h.ui()[solution].find("project2").is_some());
    assert!(h.ui()[solution].find("project2:file0").is_some());
    let status = h.app().status;
    assert_eq!(
        h.ui()[status].text(0),
        Some("Created project MyApp at C:\\Projects")
    );
}

#[test]
fn options_tree_switches_pages_and_swatches_the_selected_element() {
    let mut h = harness();
    h.send(Msg::ShowOptions);
    h.render();
    h.assert_snapshot("workbench_options");
    let tree = h.app().options.as_ref().unwrap().tree();
    assert_eq!(
        h.app().options.as_ref().unwrap().page(),
        super::options::Page::General
    );
    let fonts = h.ui()[tree].find("fonts").expect("Fonts and Colors node");
    h.send(Msg::Options(super::options::OptionsAction::Tree(Some(
        fonts,
    ))));
    h.render();
    h.assert_snapshot("workbench_options_fonts");
    let dialog = h.app().options.as_ref().unwrap();
    assert_eq!(dialog.page(), super::options::Page::Fonts);

    // Keyword is the third row; a grey foreground and bold affect the pending state and
    // the live sample.
    h.send(Msg::Options(super::options::OptionsAction::Element(Some(
        2,
    ))));
    let elements = h.app().options.as_ref().unwrap().elements();
    assert_eq!(h.ui()[elements].selection(), Some(2));
    h.send(Msg::Options(super::options::OptionsAction::Foreground(
        Some(8),
    )));
    h.send(Msg::Options(super::options::OptionsAction::Bold(true)));
    let dialog = h.app().options.as_ref().unwrap();
    assert_eq!(dialog.selected(), 2);
    let keyword = dialog.state().elements[2];
    assert_eq!(keyword.fg, super::options::PALETTE[8].1);
    assert!(keyword.bold);
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("workbench_options_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("workbench_options_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
    h.render();

    // A placeholder page shows its own title.
    let documents = h.ui()[tree].find("documents").expect("Documents node");
    h.send(Msg::Options(super::options::OptionsAction::Tree(Some(
        documents,
    ))));
    h.render();
    assert_eq!(
        h.app().options.as_ref().unwrap().page(),
        super::options::Page::Placeholder
    );
    h.assert_snapshot("workbench_options_placeholder");
    h.send(Msg::OptionsResult(bevel::ModalResult::Cancel));
}

#[test]
fn options_apply_on_ok_and_discard_on_cancel() {
    let mut h = harness();
    let before = h.app().options_state.clone();
    h.send(Msg::ShowOptions);
    h.send(Msg::Options(super::options::OptionsAction::Page(2)));
    h.send(Msg::Options(super::options::OptionsAction::LineNumbers(
        false,
    )));
    h.send(Msg::Options(super::options::OptionsAction::WordWrap(true)));
    h.send(Msg::Options(super::options::OptionsAction::TabSize(4)));
    h.send(Msg::OptionsResult(bevel::ModalResult::Ok));
    let code = h.app().code;
    assert!(!h.ui()[code].line_numbers_on());
    assert!(h.ui()[code].word_wrap_on());
    assert_eq!(h.ui()[code].tab_stops_value(), 4);
    assert!(!h.app().options_state.line_numbers);

    // The status bar follows Environment > General.
    let status = h.app().status;
    h.send(Msg::ShowOptions);
    h.send(Msg::Options(super::options::OptionsAction::ShowStatus(
        false,
    )));
    h.send(Msg::OptionsResult(bevel::ModalResult::Ok));
    assert!(!h.ui()[status].is_visible());
    h.send(Msg::ShowOptions);
    h.send(Msg::Options(super::options::OptionsAction::ShowStatus(
        true,
    )));
    h.send(Msg::OptionsResult(bevel::ModalResult::Ok));
    assert!(h.ui()[status].is_visible());

    // The designer page drives the surface's grid and snapping.
    h.send(Msg::ShowOptions);
    h.send(Msg::Options(super::options::OptionsAction::Page(3)));
    h.send(Msg::Options(super::options::OptionsAction::Grid(12)));
    h.send(Msg::Options(super::options::OptionsAction::Snap(false)));
    h.send(Msg::OptionsResult(bevel::ModalResult::Ok));
    let surface = h.app().surface;
    assert_eq!(h.ui()[surface].grid_value(), 12);
    assert!(!h.ui()[surface].snap_on());

    // Cancel leaves the committed state alone.
    h.send(Msg::ShowOptions);
    h.send(Msg::Options(super::options::OptionsAction::LineNumbers(
        true,
    )));
    h.send(Msg::OptionsResult(bevel::ModalResult::Cancel));
    assert!(!h.app().options_state.line_numbers);
    assert!(!h.ui()[code].line_numbers_on());
    assert_ne!(h.app().options_state, before);
}

#[test]
fn new_file_dialog_opens_a_document() {
    let mut h = harness();
    h.send(Msg::NewFile);
    h.render();
    h.assert_snapshot("workbench_new_file");
    assert_eq!(
        h.app().new_item.as_ref().unwrap().mode,
        super::new_project::Mode::File
    );
    h.send(Msg::NewItemAction(
        super::new_project::NewProjectAction::Template(Some(3)),
    ));
    h.send(Msg::NewItemResult(bevel::ModalResult::Ok));
    h.render();
    assert_eq!(h.app().created_docs.len(), 1);
    let doc = h.app().created_docs[0];
    assert_eq!(h.ui()[doc].title(), "Class.cs");
}

/// The zero-based caret index at the start of `line`.
fn line_start(text: &str, line: usize) -> usize {
    text.split('\n')
        .take(line)
        .map(|source| source.chars().count() + 1)
        .sum()
}

/// A window point in the middle of `line`'s text row, `dx` pixels in.
fn code_point(h: &mut Harness<Workbench>, line: usize, _dx: i32) -> Point {
    h.render();
    let memo = h.app().code;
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

fn pixel(h: &mut Harness<Workbench>, point: Point) -> (u8, u8, u8) {
    let image = h.render();
    let [r, g, b, _] = image.pixel(point.x.max(0) as u32, point.y.max(0) as u32);
    (r, g, b)
}

fn set_caret_line(h: &mut Harness<Workbench>, line: usize) {
    let memo = h.app().code;
    let text = h.ui()[memo].text().to_owned();
    let index = line_start(&text, line);
    h.ui()[memo].set_caret(index);
    h.ui()[memo].select(index, index);
    h.focus_widget(memo);
}

#[test]
fn f9_and_a_gutter_click_toggle_a_breakpoint_and_colour_the_line() {
    let mut h = harness();
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 22);

    h.press_key(Key::F(9), Modifiers::NONE);
    assert!(h.app().debugger.breakpoint(22).is_some());
    let point = code_point(&mut h, 22, 5);
    assert_eq!(
        pixel(&mut h, point),
        (
            super::debug::BREAK_BG.r,
            super::debug::BREAK_BG.g,
            super::debug::BREAK_BG.b
        ),
        "the breakpoint row is maroon"
    );

    let memo = h.app().code;
    let caret = h.ui()[memo].caret();
    let widget = h.widget_rect(memo).expect("the code pane is laid out");
    let height = h.ui()[memo].line_height();
    let gutter = h.ui()[memo].gutter_width();
    let text = h.ui()[memo].text().to_owned();
    let index = line_start(&text, 17);
    let caret_y = h.ui()[memo]
        .caret_rect_at(index)
        .expect("the line is in the code")
        .y;
    let point = Point::new(widget.x + 2 + gutter / 2, widget.y + caret_y + height / 2);
    h.click(point);
    assert!(h.app().debugger.breakpoint(17).is_some());
    assert_eq!(h.ui()[memo].caret(), caret);

    h.press_key(Key::F(9), Modifiers::NONE);
    assert!(h.app().debugger.breakpoint(22).is_none());
    assert!(h.app().debugger.breakpoint(17).is_some());
}

#[test]
fn f5_stops_at_a_breakpoint_and_the_debug_toolbar_appears() {
    let mut h = harness();
    let form = h.app().form;
    let debug_bar = h.app().debug_bar;
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 28);
    h.press_key(Key::F(9), Modifiers::NONE);
    h.press_key(Key::F(5), Modifiers::NONE);

    assert!(h.app().debugger.is_stopped());
    assert!(
        h.ui()
            .form_caption(form)
            .is_some_and(|caption| caption.ends_with("[break]"))
    );
    assert!(
        h.ui()[debug_bar].is_visible(),
        "the Debug toolbar appears while broken"
    );
    let locals = h.app().locals_view;
    assert_eq!(h.ui()[locals].item(0).text(0), "this.button1");
    assert!(
        h.ui()[locals].item(0).text(1).contains("Button"),
        "the locals show the new button"
    );

    // F10 steps over to the next line and updates Locals and Autos.
    h.press_key(Key::F(10), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(29));
    assert_eq!(h.ui()[locals].item(0).text(0), "this.button1.Name");

    // F11 steps into, and Shift+F11 steps back out to a shallower frame.
    h.press_key(Key::F(11), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(30));
    h.press_key(Key::F(11), Modifiers::SHIFT);
    assert!(
        h.app().debugger.current_line().is_some(),
        "step out lands on a line"
    );

    // Shift+F5 stops debugging: the toolbar hides, the caption drops its suffix and the
    // status bar keeps its usual text.
    let status = h.app().status;
    h.press_key(Key::F(5), Modifiers::SHIFT);
    assert_eq!(h.app().debugger.state, super::debug::State::Idle);
    assert!(!h.ui()[debug_bar].is_visible());
    assert!(
        !h.ui()
            .form_caption(form)
            .is_some_and(|caption| caption.contains("[break]"))
    );
    assert!(
        h.ui()[status].text(0).is_some(),
        "the status bar keeps its usual look and text role"
    );
    assert_eq!(h.ui()[locals].len(), 0);
}

#[test]
fn the_breakpoints_window_jumps_and_deletes() {
    let mut h = harness();
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 28);
    h.press_key(Key::F(9), Modifiers::NONE);
    set_caret_line(&mut h, 43);
    h.press_key(Key::F(9), Modifiers::NONE);
    assert_eq!(h.app().debugger.breakpoints.len(), 2);

    let panel = h.app().breakpoints_panel;
    let grid = h.app().breakpoints_grid;
    h.ui().activate_panel(panel);
    h.render();
    let rect = h
        .widget_rect(grid)
        .expect("the breakpoints grid is laid out");
    h.double_click(Point::new(rect.x + 2 + 18 + 30, rect.y + 2 + 24 + 12));
    let memo = h.app().code;
    let text = h.ui()[memo].text().to_owned();
    assert_eq!(h.ui()[memo].caret(), line_start(&text, 28));
    let outer = h.app().outer;
    assert_eq!(h.ui()[outer].active_document_id(), Some("code"));
    h.ui().activate_panel(panel);

    h.send(Msg::BreakpointSelected(1));
    h.send(Msg::DeleteSelection);
    assert_eq!(h.app().debugger.breakpoints.len(), 1);
    assert_eq!(h.app().debugger.breakpoints[0].line, 28);
}

#[test]
fn watch_one_names_are_editable_and_show_values() {
    let mut h = harness();
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 28);
    h.press_key(Key::F(9), Modifiers::NONE);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.press_key(Key::F(10), Modifiers::NONE);
    let panel = h.app().watch_panel;
    let grid = h.app().watch_grid;
    h.ui().activate_panel(panel);
    h.render();
    h.ui()[grid].select(Some((0, 0)));
    h.focus_widget(grid);
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("this.button1.Name");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().debugger.watches[0], "this.button1.Name");
    assert_eq!(
        h.ui()[grid].cell(0, 1),
        "\"button1\"",
        "the value cell follows the current locals"
    );
}

#[test]
fn quick_watch_evaluates_expands_adds_a_watch_and_edits_a_value() {
    let mut h = harness();
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 28);
    h.press_key(Key::F(9), Modifiers::NONE);
    h.press_key(Key::F(5), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(28));

    h.send(Msg::ShowQuickWatch);
    let form = h
        .app()
        .quick_watch
        .as_ref()
        .expect("QuickWatch is open")
        .form();
    assert!(h.ui().form_rect(form).is_some());
    h.send(Msg::QuickWatch(
        super::quick_watch::QuickWatchAction::Recalculate,
    ));
    let rows = h
        .app()
        .quick_watch
        .as_ref()
        .expect("QuickWatch is open")
        .rows();
    assert_eq!(rows[0].name, "this");
    assert_eq!(rows[0].value, "{Form1}");
    assert_eq!(rows[0].type_name, "Form1");
    assert_eq!(rows[0].expander, Some(false));

    // Type an object expression through the combo's text and recalculate.
    let dialog = h.app().quick_watch.as_ref().unwrap();
    let expression = dialog.expression();
    h.ui()[expression].set_text("this.button1");
    h.send(Msg::QuickWatch(
        super::quick_watch::QuickWatchAction::Recalculate,
    ));
    let rows = h
        .app()
        .quick_watch
        .as_ref()
        .expect("QuickWatch is open")
        .rows()
        .to_vec();
    assert_eq!(rows[0].name, "this.button1");
    assert_eq!(rows[0].value, "{Button}");
    assert_eq!(rows[0].type_name, "Button");
    assert_eq!(rows[0].expander, Some(false));

    h.send(Msg::QuickWatch(
        super::quick_watch::QuickWatchAction::Toggle(0),
    ));
    let rows = h
        .app()
        .quick_watch
        .as_ref()
        .expect("QuickWatch is open")
        .rows()
        .to_vec();
    assert_eq!(rows[0].expander, Some(true));
    assert!(rows.iter().any(|row| row.path == "this.button1.Location"));
    let location = rows
        .iter()
        .find(|row| row.path == "this.button1.Location")
        .expect("the expanded object shows Location");
    assert_eq!(location.value, "{X=24,Y=24}");
    assert_eq!(location.type_name, "System.Drawing.Point");
    assert_eq!(location.expander, Some(false));
    let component = rows
        .iter()
        .find(|row| row.path == "this.button1.components")
        .expect("components is a row");
    assert_eq!(component.type_name, "System.ComponentModel.Container");
    let site = rows
        .iter()
        .find(|row| row.path == "this.button1.Site")
        .expect("Site is a row");
    assert_eq!(site.type_name, "System.ComponentModel.ISite");
    let click = rows
        .iter()
        .find(|row| row.path == "this.button1.Click")
        .expect("Click is a row");
    assert_eq!(click.type_name, "System.EventHandler");

    // The Point expands to X and Y as ints.
    let location_row = rows
        .iter()
        .position(|row| row.path == "this.button1.Location")
        .expect("Location has a row index");
    h.send(Msg::QuickWatch(
        super::quick_watch::QuickWatchAction::Toggle(location_row),
    ));
    let rows = h
        .app()
        .quick_watch
        .as_ref()
        .expect("QuickWatch is open")
        .rows()
        .to_vec();
    let x = rows
        .iter()
        .find(|row| row.path == "this.button1.Location.X")
        .expect("Point.X expands");
    assert_eq!(x.name, "X");
    assert_eq!(x.value, "24");
    assert_eq!(x.type_name, "int");
    // Collapse Location again so the object snapshot shows the object's own rows.
    h.send(Msg::QuickWatch(
        super::quick_watch::QuickWatchAction::Toggle(location_row),
    ));

    h.render();
    h.assert_snapshot("workbench_quick_watch");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("workbench_quick_watch_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("workbench_quick_watch_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));

    // Add Watch puts the expression in Watch 1's first blank row.
    h.send(Msg::QuickWatch(
        super::quick_watch::QuickWatchAction::AddWatch,
    ));
    assert!(
        h.app().debugger.watches.iter().any(|w| w == "this.button1"),
        "QuickWatch's Add Watch fills Watch 1"
    );

    // Editing the Value cell changes the variable and re-evaluates the row.
    let rows = h
        .app()
        .quick_watch
        .as_ref()
        .expect("QuickWatch is open")
        .rows()
        .to_vec();
    let row = rows
        .iter()
        .position(|row| row.path == "this.button1.Text")
        .expect("the expanded object has Text");
    h.send(Msg::QuickWatch(
        super::quick_watch::QuickWatchAction::ValueEdited(row, "Changed".to_owned()),
    ));
    let rows = h
        .app()
        .quick_watch
        .as_ref()
        .expect("QuickWatch is open")
        .rows()
        .to_vec();
    let text = rows
        .iter()
        .find(|row| row.path == "this.button1.Text")
        .expect("the Text row stays expanded");
    assert_eq!(text.value, "\"Changed\"");
    assert_eq!(h.app().debugger.value("this.button1.Text"), "\"Changed\"");
}

#[test]
fn quick_watch_without_a_broken_program_reports_the_error() {
    let mut h = harness();
    h.send(Msg::ShowQuickWatch);
    let dialog = h.app().quick_watch.as_ref().expect("QuickWatch is open");
    let rows = dialog.rows();
    assert_eq!(rows[0].value, "Unable to evaluate expression.");
}

#[test]
fn watch_one_accepts_a_new_last_row_and_value_edits() {
    let mut h = harness();
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 28);
    h.press_key(Key::F(9), Modifiers::NONE);
    h.press_key(Key::F(5), Modifiers::NONE);
    let panel = h.app().watch_panel;
    let grid = h.app().watch_grid;
    h.ui().activate_panel(panel);
    h.render();
    let last = h.app().debugger.watch_rows() - 1;
    h.ui()[grid].select(Some((last, 0)));
    h.focus_widget(grid);
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("this.button1.Name");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().debugger.watches[last], "this.button1.Name");
    assert_eq!(h.ui()[grid].cell(last, 1), "\"button1\"");

    // The Value cell is editable and writes the modified value back to the debugger.
    h.ui()[grid].select(Some((last, 1)));
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("Renamed");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.app().debugger.value("this.button1.Name"),
        "\"Renamed\"",
        "editing the Value cell re-evaluates and modifies the variable"
    );
}

#[test]
fn hovering_a_stopped_local_shows_a_data_tip() {
    let mut h = harness();
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 28);
    h.press_key(Key::F(9), Modifiers::NONE);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.ui().set_tooltip_options(TooltipOptions {
        initial: Duration::ZERO,
        reshow: Duration::ZERO,
        autopop: Duration::ZERO,
        max_width: 0,
    });
    let code = h.app().code;
    h.render();
    let text = h.ui()[code].text().to_owned();
    let line = super::CODE_SOURCE[28];
    let start = line.find("Location").expect("the line names Location");
    let index = line_start(&text, 28) + start + 2;
    let caret = h.ui()[code]
        .caret_rect_at(index)
        .expect("the Location token");
    let widget = h.widget_rect(code).expect("the editor is laid out");
    h.pointer_move(Point::new(
        widget.x + caret.x + 2,
        widget.y + caret.y + caret.height / 2,
    ));
    h.run_timers_after(Duration::from_millis(1));
    assert_eq!(
        h.ui().tooltip_text(),
        Some("this.button1.Location = {X=24,Y=24}"),
        "the broken program's local appears as a data tip"
    );
}

#[test]
fn debug_windows_are_bottom_tabs() {
    let mut h = harness();
    let outer = h.app().outer;
    for id in ["autos", "locals", "watch", "callstack", "breakpoints"] {
        assert_eq!(
            h.ui()[outer].panel_side(id),
            Some(DockSide::Bottom),
            "{id} is a bottom tool tab"
        );
    }
}

#[test]
fn disassembly_registers_and_memory_are_real_debug_windows() {
    let mut h = harness();
    let outer = h.app().outer;
    h.send(Msg::ShowDisassembly);
    h.send(Msg::ShowRegisters);
    h.send(Msg::ShowMemory);
    assert_eq!(
        h.ui()[outer].panel_side("disasm"),
        Some(DockSide::Centre),
        "Disassembly is a document tab"
    );
    for id in ["registers", "memory"] {
        assert_eq!(
            h.ui()[outer].panel_side(id),
            Some(DockSide::Bottom),
            "{id} is a bottom tool tab"
        );
    }
}

#[test]
fn disassembly_stepping_updates_the_registers_and_marks_changes() {
    let mut h = harness();
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 28);
    h.press_key(Key::F(9), Modifiers::NONE);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.send(Msg::ShowDisassembly);
    h.send(Msg::ShowRegisters);
    let (disassembly, registers, eax) = {
        let cpu = &h.app().cpu;
        (cpu.disassembly, cpu.registers, super::cpu::registers(6).eax)
    };
    assert!(
        h.ui()[disassembly].text().contains("Form1.cs.29:"),
        "the stopped source line heads the disassembly"
    );
    assert!(
        h.ui()[registers]
            .text()
            .contains(&format!("EAX = {eax:08X}"))
    );

    h.press_key(Key::F(10), Modifiers::NONE);
    assert_eq!(h.app().debugger.current_line(), Some(29));
    let changed = h.app().cpu.changed.clone();
    assert!(
        changed.contains(&"EAX"),
        "EAX changed between the two script steps"
    );
}

#[test]
fn workbench_go_to_address_moves_memory_and_disassembly() {
    let mut h = harness();
    h.send(Msg::ShowMemory);
    h.send(Msg::MemoryAddress(2));
    let (memory, base) = {
        let cpu = &h.app().cpu;
        (cpu.memory, cpu.memory_base)
    };
    assert_eq!(base, 0x0012_F5E0);
    assert!(h.ui()[memory].text().starts_with("0x0012F5E0"));

    h.send(Msg::ShowDisassembly);
    h.send(Msg::DisasmAddress(9));
    let disassembly = h.app().cpu.disassembly;
    assert!(
        h.ui()[disassembly]
            .selected_text()
            .trim()
            .starts_with("00401A8E"),
        "the combo selected the requested instruction"
    );
}

#[test]
fn a_workbench_disassembly_breakpoint_hits_on_run() {
    let mut h = harness();
    h.send(Msg::ShowDisassembly);
    let disassembly = h.app().cpu.disassembly;
    let text = h.ui()[disassembly].text().to_owned();
    let line = text
        .lines()
        .position(|line| line.starts_with("Form1.cs.32:"))
        .expect("the line-32 header");
    h.ui()[disassembly].set_caret(line_start(&text, line));
    h.send(Msg::CpuCommand(super::disasm::Command::ToggleBreakpoint));
    assert!(h.app().debugger.breakpoint(31).is_some());

    h.press_key(Key::F(5), Modifiers::NONE);
    assert_eq!(
        h.app().debugger.current_line(),
        Some(31),
        "the breakpoint set in Disassembly stopped the run"
    );
}

#[test]
fn memory_columns_switch_from_the_context_menu_commands() {
    let mut h = harness();
    h.send(Msg::ShowMemory);
    h.send(Msg::CpuCommand(super::disasm::Command::MemoryColumns(8)));
    let memory = h.app().cpu.memory;
    let line = h.ui()[memory].text().lines().next().unwrap().to_owned();
    assert!(
        line.contains("48 65 6c 6c 6f 2c 20 64  "),
        "eight byte columns: {line}"
    );
    assert!(
        !line.contains("65 62 75 67"),
        "the ninth byte is on the next row"
    );

    h.send(Msg::CpuCommand(super::disasm::Command::MemoryColumns(16)));
    let line = h.ui()[memory].text().lines().next().unwrap().to_owned();
    assert!(
        line.contains("48 65 6c 6c 6f 2c 20 64 65 62 75 67 67 65 72 21"),
        "sixteen byte columns: {line}"
    );
}

#[test]
fn disassembly_and_registers_snapshot_in_every_theme() {
    let mut h = harness();
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 28);
    h.press_key(Key::F(9), Modifiers::NONE);
    h.press_key(Key::F(5), Modifiers::NONE);
    h.send(Msg::ShowDisassembly);
    h.send(Msg::ShowRegisters);
    h.render();
    h.assert_snapshot("workbench_disasm");

    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("workbench_disasm_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("workbench_disasm_vista");
}

/// Selects the designed form's MainMenu component, which brings up the in-place menu strip.
fn select_main_menu(h: &mut Harness<Workbench>) {
    let index = h
        .app()
        .components
        .iter()
        .position(|component| component.kind == super::Kind::MainMenu)
        .expect("the form has a MainMenu");
    h.send(Msg::SelectObject(Some(index)));
    h.render();
}

#[test]
fn the_menu_strip_creates_renames_and_generates_code() {
    let mut h = harness();
    show_designer(&mut h);
    // An empty menu that is not being edited reserves no bar row at all.
    let surface = h.app().surface;
    assert_eq!(
        h.ui()[surface].form_client_origin().y,
        h.ui()[surface].form_client_rect().y
    );
    // Selecting the MainMenu component shows VS.NET's in-place "Type Here" strip.
    select_main_menu(&mut h);
    // The form's content starts below the menu strip, so the controls keep their client
    // coordinates and move down by the bar height.
    let surface = h.app().surface;
    let content = h.ui()[surface].form_client_origin();
    let frame = h.ui()[surface].form_client_rect();
    assert_eq!(content.y - frame.y, h.ui().menu_bar_height());
    // The grey-bordered "Type Here" box starts the first top-level item.
    let point = menu_point(&mut h, 34, 9);
    h.click(point);
    assert!(
        h.ui()[surface]
            .menu_preview()
            .expect("the menu strip")
            .editing_text()
            .is_some()
    );
    h.type_text("&File");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().menu_items.len(), 1);
    assert_eq!(h.app().menu_items[0].text, "&File");
    assert_eq!(h.app().menu_items[0].name, "menuItem1");
    assert_eq!(h.app().menu_selection, Some(vec![0]));
    assert_eq!(h.app().menu_open, vec![0]);
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties].value(super::prop::MENU_TEXT),
        Some(&bevel::Value::Text("&File".to_owned()))
    );

    // The selected top-level item drops a submenu panel; its bottom Type Here starts Exit.
    let point = menu_point(&mut h, 20, 30);
    h.click(point);
    h.type_text("E&xit");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().menu_items[0].children.len(), 1);
    assert_eq!(h.app().menu_items[0].children[0].text, "E&xit");
    assert_eq!(h.app().menu_items[0].children[0].name, "menuItem2");

    // Arrow Left returns to File; F2 renames it in place.
    h.press_key(Key::Left, Modifiers::NONE);
    assert_eq!(h.app().menu_selection, Some(vec![0]));
    h.press_key(Key::F(2), Modifiers::NONE);
    h.type_text("&Reports");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().menu_items[0].text, "&Reports");
    // Back to Exit for the snapshot, with File's submenu open.
    h.press_key(Key::Down, Modifiers::NONE);
    h.assert_snapshot("workbench_menu_designer");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("workbench_menu_designer_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("workbench_menu_designer_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));

    // The generated InitializeComponent lines follow the model.
    let code_doc = h.app().code_doc;
    let code = h.app().code;
    h.ui().activate_panel(code_doc);
    h.render();
    let source = h.ui()[code].text().to_owned();
    assert!(source.contains("this.menuItem1 = new MenuItem();"));
    assert!(source.contains("this.menuItem1.Text = \"&Reports\";"));
    assert!(source.contains("this.menuItem2.Text = \"E&xit\";"));
}

#[test]
fn menu_items_delete_and_insert_and_edit_through_the_properties_window() {
    let mut h = harness();
    show_designer(&mut h);
    select_main_menu(&mut h);
    let point = menu_point(&mut h, 34, 9);
    h.click(point);
    h.type_text("&File");
    h.press_key(Key::Enter, Modifiers::NONE);
    let point = menu_point(&mut h, 20, 30);
    h.click(point);
    h.type_text("&Open");
    h.press_key(Key::Enter, Modifiers::NONE);

    // The selected item's rows and the Text edit round-trip both ways.
    let properties = h.app().properties;
    h.ui()[properties].select(super::prop::MENU_TEXT);
    h.focus_widget(properties);
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("&Load");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().menu_items[0].children[0].text, "&Load");

    // Checked and Shortcut edit the model and the runtime menu the strip paints.
    h.send(Msg::PropertyChanged(
        super::prop::MENU_CHECKED,
        bevel::Value::Bool(true),
    ));
    assert!(h.app().menu_items[0].children[0].checked);
    h.send(Msg::PropertyChanged(
        super::prop::MENU_SHORTCUT,
        bevel::Value::Enum(1),
    ));
    assert_eq!(
        h.app().menu_items[0].children[0].shortcut,
        Some(bevel::Shortcut::ctrl('n'))
    );
    let surface = h.app().surface;
    let menu = h.ui()[surface].menu_preview().expect("the strip").menu();
    let load = &menu.items()[0]
        .submenu()
        .expect("File has a submenu")
        .items()[0];
    assert!(load.is_checked());
    assert_eq!(load.shortcut_value(), Some(bevel::Shortcut::ctrl('n')));

    // Click the submenu item to give the strip the keyboard, then Insert/Delete.
    let point = menu_point(&mut h, 20, 28);
    h.click(point);
    h.press_key(Key::Insert, Modifiers::NONE);
    assert_eq!(h.app().menu_items[0].children.len(), 2);
    h.press_key(Key::Delete, Modifiers::NONE);
    assert_eq!(h.app().menu_items[0].children.len(), 1);

    // A '-' caption becomes a separator in the model and the runtime menu.
    let point = menu_point(&mut h, 20, 28);
    h.click(point);
    h.ui()[properties].select(super::prop::MENU_TEXT);
    h.focus_widget(properties);
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("-");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().menu_items[0].children[0].text, "-");
}

#[test]
fn broken_at_a_breakpoint_in_every_theme() {
    let mut h = harness();
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    set_caret_line(&mut h, 28);
    h.press_key(Key::F(9), Modifiers::NONE);
    h.press_key(Key::F(5), Modifiers::NONE);
    let panel = h.app().locals_panel;
    h.ui().activate_panel(panel);
    h.render();
    h.assert_snapshot("workbench_debug");

    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("workbench_debug_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("workbench_debug_vista");
}

#[test]
fn the_csharp_outline_scans_the_demo_source() {
    let outline = outline::scan(outline::Language::CSharp, &super::CODE_SOURCE.join("\r\n"));
    assert_eq!(outline.namespaces, ["BevelApp1"]);
    assert_eq!(outline.includes.len(), 3);
    let form = outline.type_named("Form1").expect("the class");
    assert_eq!(form.namespace.as_deref(), Some("BevelApp1"));
    assert_eq!(form.base.as_deref(), Some("Form"));
    let click = outline
        .member("Form1", "button1_Click")
        .expect("the handler");
    assert_eq!(click.kind, outline::Kind::Method);
    assert_eq!(
        (click.access, click.type_name.as_str()),
        (outline::Access::Private, "void")
    );
    assert_eq!(click.line, line_of("private void button1_Click"));
    assert!(outline.member("Form1", "button1").is_some());
}

fn class_node(h: &mut Harness<Workbench>, key: &str) -> bevel::NodeId {
    let view = h.app().class_view;
    h.ui()[view]
        .find(key)
        .unwrap_or_else(|| panic!("the Class View has {key}"))
}

#[test]
fn the_class_view_shows_project_namespace_bases_and_members() {
    let mut h = harness();
    let view = h.app().class_view;
    for key in [
        "project",
        "namespace",
        "type:Form1",
        "bases:Form1",
        "base:Form1:Form",
        "member:Form1:button1_Click",
        "member:Form1:button1",
        "member:Form1:InitializeComponent",
    ] {
        let node = class_node(&mut h, key);
        assert!(
            h.ui()[view].visible_nodes().contains(&node),
            "{key} is visible"
        );
    }
    let field = class_node(&mut h, "member:Form1:button1");
    assert_eq!(h.ui()[view].caption(field), Some("button1 : Button"));
    let method = class_node(&mut h, "member:Form1:button1_Click");
    assert_eq!(
        h.ui()[view].caption(method),
        Some("button1_Click(object sender, EventArgs e)")
    );
}

#[test]
fn opening_a_class_view_member_jumps_and_selects_it() {
    let mut h = harness();
    let view = h.app().class_view;
    let node = class_node(&mut h, "member:Form1:button1_Click");
    h.ui()[view].select(Some(node));
    h.send(Msg::Class(Some(node)));
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::CLASS_NAME)
            .unwrap()
            .display_text(),
        "button1_Click"
    );
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::CLASS_ACCESS)
            .unwrap()
            .display_text(),
        "Private"
    );
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::CLASS_TYPE)
            .unwrap()
            .display_text(),
        "void"
    );
    let line = h
        .app()
        .outline
        .member("Form1", "button1_Click")
        .expect("the scanned handler")
        .line
        .to_string();
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::CLASS_LINE)
            .unwrap()
            .display_text(),
        line
    );
    h.send(Msg::ClassActivated);
    let dock = h.app().outer;
    assert_eq!(h.ui()[dock].active_document_id(), Some("code"));
    let code = h.app().code;
    let text = h.ui()[code].text().to_owned();
    let member = h
        .app()
        .outline
        .member("Form1", "button1_Click")
        .expect("the scanned handler")
        .clone();
    let start = text
        .split('\n')
        .take(member.line - 1)
        .map(|line| line.chars().count() + 1)
        .sum::<usize>()
        + member.column;
    assert_eq!(h.ui()[code].selection(), (start, start + member.name.len()));
    assert_eq!(h.ui()[code].selected_text(), "button1_Click");
}

#[test]
fn class_view_sort_modes_reorder_members() {
    let mut h = harness();
    let view = h.app().class_view;
    let type_node = class_node(&mut h, "type:Form1");
    let captions = |h: &mut Harness<Workbench>, parent: bevel::NodeId| -> Vec<String> {
        let ids: Vec<bevel::NodeId> = h.ui()[view]
            .children(parent)
            .map(<[bevel::NodeId]>::to_vec)
            .unwrap_or_default();
        let mut out = Vec::new();
        for child in ids {
            if let Some(caption) = h.ui()[view].caption(child).map(str::to_owned) {
                out.push(caption);
            }
        }
        out
    };
    let by_type = captions(&mut h, type_node);
    let init = by_type
        .iter()
        .position(|caption| caption == "InitializeComponent()")
        .expect("the method");
    let field = by_type
        .iter()
        .position(|caption| caption == "button1 : Button")
        .expect("the field");
    assert!(init < field, "Sort By Type puts methods before fields");

    h.send(Msg::ClassSort(ClassSort::Alphabetic));
    let type_node = class_node(&mut h, "type:Form1");
    let alphabetic = captions(&mut h, type_node);
    let field = alphabetic
        .iter()
        .position(|caption| caption == "button1 : Button")
        .expect("the field");
    let method = alphabetic
        .iter()
        .position(|caption| caption.starts_with("button1_Click("))
        .expect("the method");
    assert!(
        field < method,
        "Alphabetically puts button1 before button1_Click"
    );

    h.send(Msg::ClassSort(ClassSort::Access));
    assert!(h.ui()[view].find("access:Form1:Public").is_some());
    assert!(h.ui()[view].find("access:Form1:Private").is_some());
    let public = h.ui()[view].find("access:Form1:Public").unwrap();
    let captions = captions(&mut h, public);
    assert!(captions.contains(&"Form1()".to_owned()));
}

#[test]
fn the_class_view_rescans_after_the_idle_debounce() {
    let mut h = harness();
    let code = h.app().code;
    let text = h.ui()[code].text().to_owned();
    let changed = text.replace(
        "        private void button1_Click",
        "        private void Extra()\n        {\n        }\n\n        private void button1_Click",
    );
    h.ui()[code].set_text(changed);
    h.send(Msg::CodeChanged);
    let view = h.app().class_view;
    assert!(h.ui()[view].find("member:Form1:Extra").is_none());
    assert!(h.app().outline_timer.is_some());
    h.run_timers_after(Duration::from_millis(300));
    assert!(h.app().outline_timer.is_none());
    assert!(h.ui()[view].find("member:Form1:Extra").is_some());
}

#[test]
fn the_object_browser_lists_members_and_describes_them() {
    let mut h = harness();
    h.send(Msg::ShowObjectBrowser);
    h.render();
    let browser = h
        .app()
        .object_browser
        .as_ref()
        .expect("the document opened");
    let (tree, members, description) = (browser.tree, browser.members, browser.description);
    for assembly in ["BevelApp1", "System", "System.Windows.Forms"] {
        assert!(
            h.ui()[tree].find(&format!("assembly:{assembly}")).is_some(),
            "{assembly} is in the tree"
        );
    }
    let ty = h.ui()[tree]
        .find("type:System.Windows.Forms:System.Windows.Forms.Button")
        .expect("the Button type");
    h.send(Msg::BrowserTree(Some(ty)));
    assert_eq!(h.ui()[members].len(), 2);
    assert_eq!(h.ui()[members].item(0).text(0), "Enabled");
    assert!(
        h.ui()[description]
            .text()
            .contains("public class Button : ButtonBase")
    );
    assert!(h.ui()[description].text().contains("A push button"));

    h.send(Msg::BrowserMember(Some(1)));
    let text = h.ui()[description].text().to_owned();
    assert!(text.contains("public void PerformClick()"));
    assert!(text.contains("Raises the Click event"));
    assert_eq!(h.ui()[members].item(1).text(0), "PerformClick");
}

#[test]
fn find_symbol_fills_the_results_window() {
    let mut h = harness();
    h.send(Msg::ShowFindSymbol);
    h.render();
    let what = h
        .app()
        .find_symbol_dialog
        .as_ref()
        .expect("the dialog is open")
        .what;
    h.ui()[what].set_text("Button");
    h.send(Msg::FindSymbolResult(bevel::ModalResult::Ok));
    assert!(h.app().symbol_panel.is_some(), "the results window exists");
    let list = h.app().symbol_list.expect("the results list");
    let count = h.ui()[list].len();
    assert!(count >= 2, "Button matches several symbols");
    let names: Vec<String> = (0..count)
        .map(|row| h.ui()[list].item(row).text(0).to_owned())
        .collect();
    assert!(names.iter().any(|name| name == "Button"));
    assert!(names.iter().any(|name| name == "button1"));
    h.send(Msg::SymbolActivated(0));
    let panel = h.app().symbol_panel.expect("the panel");
    assert_eq!(h.ui()[panel].title(), "Find Symbol Results");
}

#[test]
fn code_browser_snapshots() {
    let mut h = harness();
    let panel = h.app().class_panel;
    h.ui().activate_panel(panel);
    let node = class_node(&mut h, "member:Form1:button1_Click");
    let view = h.app().class_view;
    h.ui()[view].select(Some(node));
    h.send(Msg::Class(Some(node)));
    h.render();
    h.assert_snapshot("workbench_class_view");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("workbench_class_view_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("workbench_class_view_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));

    h.send(Msg::ShowObjectBrowser);
    let tree = h.app().object_browser.as_ref().expect("the document").tree;
    let ty = h.ui()[tree]
        .find("type:System.Windows.Forms:System.Windows.Forms.Button")
        .expect("the Button type");
    h.send(Msg::BrowserTree(Some(ty)));
    h.send(Msg::BrowserMember(Some(1)));
    h.render();
    h.assert_snapshot("workbench_object_browser");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("workbench_object_browser_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("workbench_object_browser_vista");
}

// ---------------------------------------------------------------------------------------
// The simulated compiler, Task List filter, squiggles and error navigation.

/// Runs the build timer to completion.
fn finish_build(h: &mut Harness<Workbench>) {
    for _ in 0..32 {
        if h.app().build_timer.is_none() {
            break;
        }
        h.run_timers();
    }
    assert!(h.app().build_timer.is_none(), "the build timer stopped");
}

#[test]
fn a_failed_build_fills_the_task_list_and_squiggles_the_editor() {
    let mut h = harness();
    h.send(Msg::IntroduceErrors);
    h.send(Msg::BuildSolution);
    finish_build(&mut h);
    let output = h.app().output;
    let text = h.ui()[output].text().to_owned();
    assert!(
        text.contains("error CS0103: The name 'MissingMethod'"),
        "{text}"
    );
    assert!(text.contains("warning CS0219"), "{text}");
    assert!(
        text.contains("Build: 0 succeeded, 1 failed, 0 skipped"),
        "{text}"
    );
    assert_eq!(
        h.app().task_filter_index,
        0,
        "the Task List filters to build errors"
    );
    assert_eq!(h.app().task_rows.len(), 2);
    let first = h.app().tasks[h.app().task_rows[0]].clone();
    assert_eq!(first.kind, "Error");
    assert!(first.description.starts_with("CS0103:"));
    assert_eq!(first.file, "Form1.cs");
    assert_eq!(h.app().tasks[h.app().task_rows[1]].kind, "Warning");

    let code = h.app().code;
    assert_eq!(h.ui()[code].decorations().len(), 2);
    assert!(
        h.ui()[code].decorations()[0]
            .hint
            .as_deref()
            .unwrap_or("")
            .contains("CS0103")
    );

    // Activating the first Task List row opens the code at the error.
    let row = 0;
    h.send(Msg::TaskActivated(row));
    let caret = h.ui()[code].caret();
    assert_eq!(caret, line_offset(first.line) + first.column);
    assert_eq!(
        h.app().current_error,
        None,
        "a task jump does not F8-select"
    );
}

#[test]
fn f8_and_shift_f8_cycle_the_build_errors() {
    let mut h = harness();
    let code = h.app().code;
    let text = h.ui()[code].text().to_owned().replace(
        "            label1.Text = checkBox1.Checked ? \"Checked\" : \"Unchecked\";",
        "            this.AlsoMissing();\n            label1.Text = checkBox1.Checked ? \"Checked\" : \"Unchecked\";",
    );
    h.ui()[code].set_text(text);
    h.send(Msg::IntroduceErrors);
    h.send(Msg::BuildSolution);
    finish_build(&mut h);
    let errors: Vec<usize> = h
        .app()
        .build_diagnostics
        .iter()
        .enumerate()
        .filter(|(_, item)| item.severity == Severity::Error)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(errors.len(), 2);
    h.press_key(Key::F(8), Modifiers::NONE);
    assert_eq!(h.app().current_error, Some(errors[0]));
    let diagnostic = h.app().build_diagnostics[errors[0]].clone();
    let status = h.app().status;
    let expected = format!(
        "Ln {}, Col {}, Ch {}",
        diagnostic.line,
        diagnostic.column + 1,
        diagnostic.column + 1
    );
    assert_eq!(
        h.ui()[status].text(1),
        Some(expected.as_str()),
        "F8 updates the position panel"
    );
    h.press_key(Key::F(8), Modifiers::NONE);
    assert_eq!(h.app().current_error, Some(errors[1]));
    h.press_key(Key::F(8), Modifiers::SHIFT);
    assert_eq!(h.app().current_error, Some(errors[0]));
}

#[test]
fn fixing_the_source_and_rebuilding_clears_the_task_list_and_squiggles() {
    let mut h = harness();
    let code = h.app().code;
    let original = h.ui()[code].text().to_owned();
    h.send(Msg::IntroduceErrors);
    h.send(Msg::BuildSolution);
    finish_build(&mut h);
    assert_eq!(h.ui()[code].decorations().len(), 2);
    assert!(h.app().tasks.iter().any(|task| task.build));

    h.ui()[code].set_text(original);
    h.send(Msg::BuildSolution);
    finish_build(&mut h);
    assert!(h.app().build_diagnostics.is_empty());
    assert!(h.ui()[code].decorations().is_empty());
    assert!(h.app().tasks.iter().all(|task| !task.build));
    assert_eq!(
        h.app().task_rows.len(),
        0,
        "the build-error filter is empty"
    );
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(0), Some("Build succeeded"));
}

#[test]
fn hovering_a_build_squiggle_shows_the_compiler_message() {
    let mut h = harness();
    h.send(Msg::IntroduceErrors);
    h.send(Msg::BuildSolution);
    finish_build(&mut h);
    h.ui().set_tooltip_options(TooltipOptions {
        initial: Duration::ZERO,
        reshow: Duration::ZERO,
        autopop: Duration::ZERO,
        max_width: 0,
    });
    let code = h.app().code;
    let diagnostic = h.app().build_diagnostics[0].clone();
    h.send(Msg::NextBuildError);
    h.render();
    let text = h.ui()[code].text().to_owned();
    let index = line_start(&text, diagnostic.line - 1) + diagnostic.column;
    let caret = h.ui()[code].caret_rect_at(index).expect("the error row");
    let widget = h.widget_rect(code).expect("the editor is laid out");
    h.pointer_move(Point::new(
        widget.x + caret.x + 4,
        widget.y + caret.y + caret.height / 2,
    ));
    h.run_timers_after(Duration::from_millis(1));
    let expected = format!("{}: {}", diagnostic.code, diagnostic.message);
    assert_eq!(h.ui().tooltip_text(), Some(expected.as_str()));
}

#[test]
fn a_failed_build_in_every_theme() {
    let mut h = harness();
    h.send(Msg::IntroduceErrors);
    h.send(Msg::BuildSolution);
    finish_build(&mut h);
    h.send(Msg::TaskActivated(0));
    h.render();
    h.assert_snapshot("workbench_build_errors");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("workbench_build_errors_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("workbench_build_errors_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
}

// ---------------------------------------------------------------------------------------
// Find in Files, Find Results 1 and F4/Shift+F4.

/// Opens Find in Files, types `text` and presses Find. Returns the result rows.
fn find_in_files(h: &mut Harness<Workbench>, text: &str) {
    h.send(Msg::ShowFindInFiles);
    let what = h
        .app()
        .find_files
        .as_ref()
        .expect("the Find in Files dialog is open")
        .what_field();
    h.ui()[what].set_text(text);
    h.send(Msg::FindFilesSubmit);
}

#[test]
fn find_in_files_fills_find_results_1_and_a_result_jumps() {
    let mut h = harness();
    find_in_files(&mut h, "AssemblyTitle");
    assert!(h.app().find_files.is_none(), "Find closes the dialog");
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(0), Some("Search complete"));
    let list = h.app().find_list;
    assert_eq!(h.ui()[list].len(), 3, "criteria, one hit, totals");
    assert_eq!(
        h.ui()[list].text(0),
        "Find all \"AssemblyTitle\", Look in subfolders, Current Project"
    );
    assert_eq!(
        h.ui()[list].text(1),
        "  C:\\Projects\\BevelApp1\\AssemblyInfo.cs(4):  [assembly: AssemblyTitle(\"BevelApp1\")]"
    );
    assert_eq!(
        h.ui()[list].text(2),
        "Total found: 1    Matching files: 1    Total files searched: 3"
    );
    let panel = h.app().find_panel;
    assert_eq!(h.ui()[panel].title(), "Find Results 1");

    h.send(Msg::FindActivated(1));
    let outer = h.app().outer;
    assert_eq!(
        h.ui()[outer].active_document_id(),
        Some("file_assemblyinfo_cs"),
        "the generated file opens in its own tab"
    );
    let memo = h.app().companion_docs[0].memo;
    assert_eq!(h.ui()[memo].selected_text(), "AssemblyTitle");
    let expected = super::offset_of(h.ui()[memo].text(), 4, 11);
    assert_eq!(h.ui()[memo].caret(), expected);
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(0), Some("AssemblyInfo.cs (4, 12)"));
    assert_eq!(h.ui()[status].text(1), Some("Ln 4, Col 12"));
}

#[test]
fn find_in_files_reports_no_matches() {
    let mut h = harness();
    find_in_files(&mut h, "no_such_symbol_anywhere");
    let list = h.app().find_list;
    assert_eq!(h.ui()[list].len(), 2, "criteria and totals, no hit lines");
    assert_eq!(
        h.ui()[list].text(1),
        "Total found: 0    Matching files: 0    Total files searched: 3"
    );
    assert!(h.app().find_rows.iter().all(|row| row.is_none()));
    assert!(h.app().finds.is_empty());
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(0), Some("Search complete"));
}

#[test]
fn find_results_lists_each_line_once_and_counts_every_match() {
    let mut h = harness();
    find_in_files(&mut h, "button");
    let finds = h.app().finds.clone();
    assert!(finds.len() >= 2, "several lines match");
    let mut seen = Vec::new();
    for hit in &finds {
        let key = (hit.file.clone(), hit.line);
        assert!(!seen.contains(&key), "{} appears twice", hit.file);
        seen.push(key);
    }
    let total: usize = finds.iter().map(|hit| hit.matches).sum();
    assert!(total > finds.len(), "some lines hold two matches");
    let index = finds
        .iter()
        .position(|hit| hit.text.contains("this.button1 = new Button();"))
        .expect("the line with two matches");
    let double = finds[index].clone();
    assert_eq!(double.matches, 2);
    h.send(Msg::FindActivated(index + 1));
    let memo = h.app().code;
    assert_eq!(h.ui()[memo].selected_text(), "button");
    assert_eq!(
        h.ui()[memo].caret(),
        super::offset_of(h.ui()[memo].text(), double.line, double.column),
        "F4/activation selects the line's first match"
    );
    assert_eq!(h.app().find_index, Some(index));
    let list = h.app().find_list;
    let rows_count = h.ui()[list].len();
    assert_eq!(rows_count, finds.len() + 2);
    let rows: Vec<String> = (1..rows_count - 1)
        .map(|row| h.ui()[list].text(row))
        .collect();
    let mut unique = rows.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), rows.len(), "no duplicate result rows");
    let rows_count = h.ui()[list].len();
    let last = h.ui()[list].text(rows_count - 1);
    assert!(
        last.starts_with(&format!("Total found: {total}    ")),
        "{last}"
    );
}

#[test]
fn f4_and_shift_f4_cycle_the_find_results() {
    let mut h = harness();
    find_in_files(&mut h, "button1");
    assert!(h.app().finds.len() >= 2, "button1 appears several times");
    let lines: Vec<(String, usize)> = h
        .app()
        .finds
        .iter()
        .map(|hit| (hit.file.clone(), hit.line))
        .collect();
    let mut unique = lines.clone();
    unique.dedup();
    assert_eq!(unique.len(), lines.len(), "F4 steps through lines once");
    h.press_key(Key::F(4), Modifiers::NONE);
    let first = h.app().find_index.expect("F4 selects the first result");
    h.press_key(Key::F(4), Modifiers::NONE);
    let second = h.app().find_index.expect("F4 moves on");
    assert_ne!(first, second);
    h.press_key(Key::F(4), Modifiers::SHIFT);
    assert_eq!(h.app().find_index, Some(first), "Shift+F4 goes back");
    let memo = h.app().code;
    assert_eq!(h.ui()[memo].selected_text(), "button1");
}

#[test]
fn the_find_in_files_dialog_shows_the_measured_controls() {
    let mut h = harness();
    h.send(Msg::ShowFindInFiles);
    let dialog = h.app().find_files.as_ref().expect("the dialog is open");
    let (look_in, syntax, regex, file_types) = (
        dialog.look_in_field(),
        dialog.syntax(),
        dialog.regex_check(),
        dialog.file_types_field(),
    );
    assert_eq!(h.ui()[look_in].selection(), Some(0), "Current Project");
    assert_eq!(h.ui()[syntax].len(), 2);
    assert!(!h.ui()[regex].is_checked());
    assert_eq!(h.ui()[file_types].text(), "*.*; *.cs");
    h.send(Msg::FindFilesCancel);
    assert!(h.app().find_files.is_none());
}

#[test]
fn the_find_in_files_dialog_fits_its_contents_in_every_theme() {
    let mut h = harness();
    for theme in [ThemeChoice::Classic, ThemeChoice::Xp, ThemeChoice::Vista] {
        h.send(Msg::Theme(theme));
        h.send(Msg::ShowFindInFiles);
        h.render();
        let (form, labels, groups, buttons, checks, combos) = {
            let dialog = h.app().find_files.as_ref().expect("the dialog is open");
            (
                dialog.form(),
                dialog.labels(),
                dialog.groups(),
                dialog.buttons(),
                dialog.checkboxes(),
                dialog.combos(),
            )
        };
        let outer = h.form_rect(form).expect("the dialog is placed");
        let client = super::find_files::client_rect(outer, h.ui().theme());
        let mut rects = Vec::new();
        for handle in labels {
            rects.push(h.widget_rect(handle).expect("a label is laid out"));
        }
        for handle in groups {
            rects.push(h.widget_rect(handle).expect("a group is laid out"));
        }
        for handle in buttons {
            rects.push(h.widget_rect(handle).expect("a button is laid out"));
        }
        for handle in checks {
            rects.push(h.widget_rect(handle).expect("a check box is laid out"));
        }
        for handle in combos {
            rects.push(h.widget_rect(handle).expect("a combo box is laid out"));
        }
        for rect in &rects {
            assert!(
                rect.x >= client.x
                    && rect.y >= client.y
                    && rect.right() <= client.right()
                    && rect.bottom() <= client.bottom(),
                "{theme:?}: {rect:?} is outside the client {client:?}"
            );
        }
        let bottom = rects.iter().map(|rect| rect.bottom()).max().unwrap();
        assert!(
            client.bottom() - bottom >= 7,
            "{theme:?}: only {} px below the buttons",
            client.bottom() - bottom
        );
        h.send(Msg::FindFilesCancel);
    }
}

#[test]
fn format_commands_align_and_size_a_three_control_selection() {
    let mut h = harness();
    show_designer(&mut h);
    let point = design_point(&mut h, 1);
    h.click(point);
    h.hold(Modifiers::CTRL);
    for index in [2, 3] {
        let point = design_point(&mut h, index);
        h.click(point);
    }
    h.hold(Modifiers::NONE);
    assert_eq!(h.app().selection.len(), 3);
    assert_eq!(h.app().selection.last(), Some(&3));

    // Align Rights copies the primary's right edge (x 24 + width 160).
    h.send(Msg::Layout(layout_tools::Command::AlignRights));
    assert_eq!(h.app().components[1].left, 64);
    assert_eq!(h.app().components[2].left, 64);
    assert_eq!(h.app().components[3].left, 24);

    // Make Same Width copies the primary text box's 160 px width.
    h.send(Msg::Layout(layout_tools::Command::SameWidth));
    assert_eq!(h.app().components[1].width, 160);
    assert_eq!(h.app().components[2].width, 160);

    // Center in Form moves the primary too; the Properties window shows the new Location.
    h.send(Msg::Layout(layout_tools::Command::CenterHorizontally));
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::LOCATION)
            .expect("the Location row")
            .display_text(),
        "150, 90"
    );

    // Each command is one undo step; three undos put the original model back.
    h.send(Msg::Undo);
    h.send(Msg::Undo);
    h.send(Msg::Undo);
    assert_eq!(h.app().components[1].left, 24);
    assert_eq!(h.app().components[2].left, 24);
    assert_eq!(h.app().components[3].left, 24);
    assert_eq!(h.app().components[1].width, 120);
}

#[test]
fn layout_toolbar_buttons_enable_with_the_selection() {
    let mut h = harness();
    show_designer(&mut h);
    let bar = h.app().layout_bar;
    assert!(
        h.ui()[bar].is_visible(),
        "the Layout toolbar shows with the designer"
    );
    let align = layout_tools::button_index(layout_tools::Command::AlignLefts).expect("a button");
    let same = layout_tools::button_index(layout_tools::Command::SameWidth).expect("a button");
    let spacing =
        layout_tools::button_index(layout_tools::Command::SpaceHorizontalEqual).expect("a button");
    let grid = layout_tools::button_index(layout_tools::Command::AlignToGrid).expect("a button");

    let point = design_point(&mut h, 1);
    h.click(point);
    assert!(!h.ui()[bar].is_button_enabled(align));
    assert!(!h.ui()[bar].is_button_enabled(same));
    assert!(!h.ui()[bar].is_button_enabled(spacing));
    assert!(
        h.ui()[bar].is_button_enabled(grid),
        "one control can align to the grid"
    );

    h.hold(Modifiers::CTRL);
    for index in [2, 3] {
        let point = design_point(&mut h, index);
        h.click(point);
    }
    h.hold(Modifiers::NONE);
    assert!(h.ui()[bar].is_button_enabled(align));
    assert!(h.ui()[bar].is_button_enabled(same));
    assert!(h.ui()[bar].is_button_enabled(spacing));

    // View → Toolbars → Layout hides and shows the bar again.
    h.send(Msg::ToggleLayoutBar);
    assert!(!h.ui()[bar].is_visible());
    h.send(Msg::ToggleLayoutBar);
    assert!(h.ui()[bar].is_visible());

    // The Tab Order check button stays enabled and down in that view; the layout commands
    // are disabled while it is open.
    let tab = layout_tools::tab_order_button_index();
    assert!(h.ui()[bar].is_button_enabled(tab));
    assert!(!h.ui()[bar].is_down(tab));
    h.send(Msg::ToggleTabOrder);
    assert!(h.ui()[bar].is_button_enabled(tab));
    assert!(h.ui()[bar].is_down(tab));
    assert!(!h.ui()[bar].is_button_enabled(align));
    assert!(!h.ui()[bar].is_button_enabled(grid));
    h.send(Msg::ToggleTabOrder);
    assert!(!h.ui()[bar].is_down(tab));
    assert!(h.ui()[bar].is_button_enabled(align));
}

#[test]
fn tab_indexes_are_distinct_in_creation_order() {
    let mut h = harness();
    show_designer(&mut h);
    let indexes: Vec<i32> = h.app().components[1..=4]
        .iter()
        .map(|component| component.tab_index)
        .collect();
    assert_eq!(indexes, [0, 1, 2, 3]);
    let properties = h.app().properties;

    let point = design_point(&mut h, 1);
    h.click(point);
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::TAB_INDEX)
            .expect("the TabIndex row")
            .display_text(),
        "0"
    );
    let point = design_point(&mut h, 4);
    h.click(point);
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::TAB_INDEX)
            .expect("the TabIndex row")
            .display_text(),
        "3"
    );
}

#[test]
fn tab_order_view_assigns_indexes_in_click_order() {
    let mut h = harness();
    show_designer(&mut h);
    h.send(Msg::ToggleTabOrder);
    assert!(h.app().tab_order);
    let surface = h.app().surface;
    assert!(h.ui()[surface].is_tab_order_view());

    let point = design_point(&mut h, 1);
    h.click(point);
    let point = design_point(&mut h, 2);
    h.click(point);
    assert_eq!(h.app().components[1].tab_index, 0);
    assert_eq!(h.app().components[2].tab_index, 1);
    assert_eq!(h.app().components[3].tab_index, 2);
    assert_eq!(h.app().components[4].tab_index, 3);
    let properties = h.app().properties;
    assert_eq!(
        h.ui()[properties]
            .row_by_id(super::prop::TAB_INDEX)
            .expect("the TabIndex row")
            .display_text(),
        "1"
    );
    h.render();
    h.assert_snapshot("workbench_tab_order");

    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.app().tab_order);
    assert!(!h.ui()[surface].is_tab_order_view());
}

#[test]
fn tab_order_clicks_use_click_order_not_creation_order() {
    let mut h = harness();
    show_designer(&mut h);
    h.send(Msg::ToggleTabOrder);
    let point = design_point(&mut h, 3);
    h.click(point);
    assert_eq!(h.app().components[3].tab_index, 0);
    let point = design_point(&mut h, 4);
    h.click(point);
    assert_eq!(h.app().components[4].tab_index, 1);
    assert_eq!(h.app().components[1].tab_index, 0);
}

#[test]
fn a_locked_control_cannot_be_dragged() {
    let mut h = harness();
    show_designer(&mut h);
    let point = design_point(&mut h, 1);
    h.click(point);
    h.send(Msg::Layout(layout_tools::Command::LockControls));
    assert!(h.app().components[1].locked);

    let before = h.app().components[1].rect();
    let start = design_point(&mut h, 1);
    h.drag(start, Point::new(start.x + 20, start.y + 20));
    assert_eq!(h.app().components[1].rect(), before);

    h.send(Msg::Undo);
    assert!(!h.app().components[1].locked);
}

#[test]
fn the_designer_shows_three_selected_controls_and_the_layout_toolbar() {
    let mut h = harness();
    show_designer(&mut h);
    let point = design_point(&mut h, 1);
    h.click(point);
    h.hold(Modifiers::CTRL);
    for index in [2, 3] {
        let point = design_point(&mut h, index);
        h.click(point);
    }
    h.hold(Modifiers::NONE);
    assert_eq!(h.app().selection.len(), 3);
    h.assert_snapshot("workbench_layout_multiselect");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("workbench_layout_multiselect_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("workbench_layout_multiselect_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
}

#[test]
fn find_in_files_dialog_and_results_snapshots() {
    let mut h = harness();
    for (theme, name) in [
        (ThemeChoice::Classic, "workbench_find_files"),
        (ThemeChoice::Xp, "workbench_find_files_xp"),
        (ThemeChoice::Vista, "workbench_find_files_vista"),
    ] {
        h.send(Msg::Theme(theme));
        h.send(Msg::ShowFindInFiles);
        let what = h
            .app()
            .find_files
            .as_ref()
            .expect("the dialog is open")
            .what_field();
        h.ui()[what].set_text("button");
        h.render();
        h.assert_snapshot(name);
        h.send(Msg::FindFilesCancel);
    }
    h.send(Msg::Theme(ThemeChoice::Classic));
    h.send(Msg::ShowFindInFiles);
    let what = h
        .app()
        .find_files
        .as_ref()
        .expect("the dialog is open")
        .what_field();
    h.ui()[what].set_text("button");
    h.send(Msg::FindFilesSubmit);
    h.render();
    h.assert_snapshot("workbench_find_results");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.render();
    h.assert_snapshot("workbench_find_results_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.render();
    h.assert_snapshot("workbench_find_results_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
}

#[test]
fn data_link_radios_have_defaults_groups_and_credential_states() {
    let mut h = harness();
    h.send(Msg::Server(super::server_explorer::Event::ConnectDatabase));
    let (integrated, specific, database, attach, user, password, blank, save) = {
        let dialog = h.app().server.data_link.as_ref().expect("dialog open");
        (
            dialog.integrated_radio(),
            dialog.specific_radio(),
            dialog.database_radio(),
            dialog.attach_radio(),
            dialog.user_edit(),
            dialog.password_edit(),
            dialog.blank_password_box(),
            dialog.save_password_box(),
        )
    };
    assert!(h.ui()[integrated].is_checked());
    assert!(!h.ui()[specific].is_checked());
    assert!(h.ui()[database].is_checked());
    assert!(!h.ui()[attach].is_checked());
    assert!(!h.ui()[user].is_enabled());
    assert!(!h.ui()[password].is_enabled());
    assert!(!h.ui()[blank].is_enabled());
    assert!(!h.ui()[save].is_enabled());

    // Choosing the specific log-on clears only its partner and enables the credentials.
    let rect = h
        .widget_rect(specific)
        .expect("the specific radio is laid out");
    h.click(Point::new(rect.x + 8, rect.y + 8));
    assert!(!h.ui()[integrated].is_checked());
    assert!(h.ui()[specific].is_checked());
    assert!(h.ui()[user].is_enabled());
    assert!(h.ui()[password].is_enabled());
    assert!(h.ui()[blank].is_enabled());
    assert!(h.ui()[save].is_enabled());
    assert!(
        h.ui()[database].is_checked(),
        "the other group is untouched"
    );

    // The database pair is independent of the log-on pair.
    let rect = h.widget_rect(attach).expect("the attach radio is laid out");
    h.click(Point::new(rect.x + 8, rect.y + 8));
    assert!(!h.ui()[database].is_checked());
    assert!(h.ui()[attach].is_checked());
    assert!(
        h.ui()[specific].is_checked(),
        "the log-on choice is untouched"
    );

    let rect = h
        .widget_rect(integrated)
        .expect("the integrated radio is laid out");
    h.click(Point::new(rect.x + 8, rect.y + 8));
    assert!(h.ui()[integrated].is_checked());
    assert!(!h.ui()[specific].is_checked());
    assert!(!h.ui()[user].is_enabled());
    assert!(!h.ui()[password].is_enabled());
    assert!(!h.ui()[blank].is_enabled());
    assert!(!h.ui()[save].is_enabled());
    assert!(
        h.ui()[attach].is_checked(),
        "the database choice is untouched"
    );
    h.send(Msg::Server(super::server_explorer::Event::DataLinkResult(
        bevel::ModalResult::Cancel,
    )));
}

#[test]
fn command_window_completes_runs_aliases_and_recalls_history() {
    let mut h = harness();
    h.send(Msg::ShowCommandWindow);
    let (memo, panel) = (h.app().command.memo, h.app().command.panel);
    h.focus_widget(memo);
    h.type_text("Fil");
    assert!(
        h.ui()[memo].completion_open(),
        "typing opens the command list"
    );
    let selected = h.ui()[memo].completion_selected().map(str::to_owned);
    let rows = h.ui()[memo].completion_visible_rows();
    let text = h.ui()[memo].text().to_owned();
    assert_eq!(text, "> Fil");
    assert_eq!(rows, 15, "all File.* commands match the prefix");
    assert_eq!(selected.as_deref(), Some("File.Exit"));
    h.press_key(Key::Escape, Modifiers::NONE);
    for _ in 0..3 {
        h.press_key(Key::Backspace, Modifiers::NONE);
    }
    h.type_text("bld");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(
        h.app().build_timer.is_some(),
        "the bld alias runs Build.BuildSolution"
    );
    // Build switches to Output, as the real IDE does; come back before recalling history.
    h.send(Msg::ShowCommandWindow);
    h.focus_widget(memo);
    // The memo keeps the typed line and starts a fresh prompt.
    assert!(h.ui()[memo].text().contains("> bld"));
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "> bld\n> bld");
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "> bld\n> ");
    assert_eq!(h.ui()[panel].title(), "Command Window");
}

#[test]
fn command_window_immediate_mode_evaluates_and_switches_back() {
    let mut h = harness();
    h.send(Msg::GutterClick(17));
    h.send(Msg::StartDebugging);
    assert!(h.app().debugger.is_stopped());
    h.send(Msg::ShowCommandWindow);
    let (memo, panel) = (h.app().command.memo, h.app().command.panel);
    h.focus_widget(memo);
    h.type_text("immed");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().command.mode, super::command_window::Mode::Immediate);
    assert_eq!(h.ui()[panel].title(), "Command Window - Immediate");
    h.type_text("? 1 + 2");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().command.lines.last().map(String::as_str), Some("3"));
    h.type_text(">cmd");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().command.mode, super::command_window::Mode::Command);
    assert_eq!(h.ui()[panel].title(), "Command Window");
}

#[test]
fn server_explorer_expands_tables_and_connects_a_database() {
    let mut h = harness();
    let tree = h.app().server.tree;
    h.send(Msg::Server(super::server_explorer::Event::Refresh));
    let tables = h.ui()[tree]
        .find("conn:0:tables")
        .expect("the fake database has Tables");
    h.ui()[tree].expand(tables);
    let table = h.ui()[tree]
        .find("conn:0:table:0")
        .expect("Customers is listed");
    assert_eq!(h.ui()[tree].caption(table), Some("Customers"));
    h.ui()[tree].expand(table);
    let columns = h.ui()[tree].children(table).unwrap();
    assert_eq!(columns.len(), 4, "the table lists its columns");

    h.send(Msg::Server(super::server_explorer::Event::ConnectDatabase));
    let dialog = h.app().server.data_link.as_ref().expect("dialog open");
    let pages = dialog.pages();
    let advanced = dialog.advanced_list();
    let all = dialog.all_list();
    assert_eq!(h.ui()[pages].page_count(), 4);
    assert_eq!(h.ui()[pages].active_page(), 1, "Connection is the default");
    assert_eq!(h.ui()[advanced].columns().len(), 2);
    assert_eq!(h.ui()[all].len(), 4);
    h.send(Msg::Server(super::server_explorer::Event::DataLink(
        super::server_explorer::DataLinkAction::Test,
    )));
    h.send(Msg::Server(super::server_explorer::Event::DataLinkResult(
        bevel::ModalResult::Ok,
    )));
    assert!(h.app().server.data_link.is_none());
    assert_eq!(h.app().server.connections.len(), 2);
    assert!(h.ui()[tree].find("conn:1").is_some());
}

#[test]
fn macro_explorer_runs_a_macro_into_output() {
    let mut h = harness();
    h.send(Msg::ShowMacroExplorer);
    let tree = h.app().macro_explorer.tree;
    let node = h.ui()[tree]
        .find("macro:RecordingModule")
        .expect("RecordingModule is in MyMacros");
    h.ui()[tree].select(Some(node));
    h.send(Msg::Macro(super::macro_explorer::Event::Activate));
    let output = h.app().output;
    assert!(h.ui()[output].text().contains("Macro RecordingModule"));
    h.send(Msg::Macro(super::macro_explorer::Event::Command(
        super::macro_explorer::Command::NewModule,
        String::new(),
    )));
    assert!(h.ui()[tree].find("module:Module2").is_some());
}

#[test]
fn command_window_snapshots_in_every_theme() {
    for (theme, name) in [
        (ThemeChoice::Classic, "workbench_command"),
        (ThemeChoice::Xp, "workbench_command_xp"),
        (ThemeChoice::Vista, "workbench_command_vista"),
    ] {
        let mut h = harness();
        h.send(Msg::Theme(theme));
        h.send(Msg::ShowCommandWindow);
        let memo = h.app().command.memo;
        h.focus_widget(memo);
        h.type_text("Fil");
        assert!(h.ui()[memo].completion_open());
        h.assert_snapshot(name);
    }
}

#[test]
fn server_explorer_snapshots_in_every_theme() {
    for (theme, name) in [
        (ThemeChoice::Classic, "workbench_server_explorer"),
        (ThemeChoice::Xp, "workbench_server_explorer_xp"),
        (ThemeChoice::Vista, "workbench_server_explorer_vista"),
    ] {
        let mut h = harness();
        h.send(Msg::Theme(theme));
        let outer = h.app().outer;
        let server = h.app().server.panel;
        if let Some(mut layout) = h.ui().dock_layout(outer) {
            for panel in &mut layout.panels {
                if panel.id == "server" {
                    panel.auto_hidden = false;
                }
            }
            h.ui().apply_dock_layout(outer, &layout);
        }
        h.ui().activate_panel(server);
        let tree = h.app().server.tree;
        let connection = h.ui()[tree].find("conn:0").unwrap();
        let tables = h.ui()[tree].find("conn:0:tables").unwrap();
        let table = h.ui()[tree].find("conn:0:table:0").unwrap();
        h.ui()[tree].expand(connection);
        h.ui()[tree].expand(tables);
        h.ui()[tree].expand(table);
        h.ui()[tree].select(Some(table));
        h.assert_snapshot(name);
    }
}

#[test]
fn data_link_dialog_snapshot() {
    let mut h = harness();
    h.send(Msg::Server(super::server_explorer::Event::ConnectDatabase));
    h.render();
    h.assert_snapshot("workbench_datalink");
    h.send(Msg::Server(super::server_explorer::Event::DataLinkResult(
        bevel::ModalResult::Cancel,
    )));
}

#[test]
fn data_link_connection_controls_fit_the_page() {
    let mut h = harness();
    h.send(Msg::Server(super::server_explorer::Event::ConnectDatabase));
    h.render();
    let (
        form,
        sheet,
        server,
        refresh,
        integrated,
        specific,
        blank_password,
        save_password,
        user,
        password,
        database_radio,
        database,
        attach_radio,
        attach_name,
        attach_file,
        attach_browse,
        buttons,
    ) = {
        let dialog = h.app().server.data_link.as_ref().expect("dialog open");
        (
            dialog.form(),
            dialog.connection_sheet(),
            dialog.server_combo(),
            dialog.refresh_button(),
            dialog.integrated_radio(),
            dialog.specific_radio(),
            dialog.blank_password_box(),
            dialog.save_password_box(),
            dialog.user_edit(),
            dialog.password_edit(),
            dialog.database_radio(),
            dialog.database_combo(),
            dialog.attach_radio(),
            dialog.attach_name_edit(),
            dialog.attach_file_edit(),
            dialog.attach_browse_button(),
            dialog.buttons(),
        )
    };
    let outer = h.form_rect(form).expect("the dialog is placed");
    let client = super::find_files::client_rect(outer, h.ui().theme());
    let page = h
        .widget_rect(sheet)
        .expect("the connection page is laid out");
    let rects = [
        h.widget_rect(server),
        h.widget_rect(refresh),
        h.widget_rect(integrated),
        h.widget_rect(specific),
        h.widget_rect(blank_password),
        h.widget_rect(save_password),
        h.widget_rect(user),
        h.widget_rect(password),
        h.widget_rect(database_radio),
        h.widget_rect(database),
        h.widget_rect(attach_radio),
        h.widget_rect(attach_name),
        h.widget_rect(attach_file),
        h.widget_rect(attach_browse),
    ];
    for rect in rects.into_iter().flatten() {
        assert!(
            rect.x >= page.x
                && rect.y >= page.y
                && rect.right() <= page.right()
                && rect.bottom() <= page.bottom(),
            "{rect:?} is outside the connection page {page:?}"
        );
    }
    let mut bottoms = Vec::new();
    for handle in buttons {
        let rect = h.widget_rect(handle).expect("a button is laid out");
        assert!(
            rect.x >= client.x
                && rect.y >= client.y
                && rect.right() <= client.right()
                && rect.bottom() <= client.bottom(),
            "{rect:?} is outside the client {client:?}"
        );
        bottoms.push(rect.bottom());
    }
    assert_eq!(bottoms[0], bottoms[1]);
    assert_eq!(bottoms[1], bottoms[2]);
    assert!(!h.ui()[attach_name].is_enabled());
    assert!(!h.ui()[attach_file].is_enabled());
    assert!(!h.ui()[attach_browse].is_enabled());
    h.send(Msg::Server(super::server_explorer::Event::DataLink(
        super::server_explorer::DataLinkAction::Attach(true),
    )));
    assert!(h.ui()[attach_name].is_enabled());
    assert!(h.ui()[attach_file].is_enabled());
    assert!(h.ui()[attach_browse].is_enabled());
    h.send(Msg::Server(super::server_explorer::Event::DataLinkResult(
        bevel::ModalResult::Cancel,
    )));
}

#[test]
fn dynamic_help_follows_the_button_selection_and_opens_a_topic() {
    let mut h = harness();
    h.send(Msg::Help(HelpMsg::Show(HelpWindow::Dynamic)));
    show_designer(&mut h);
    let button = design_point(&mut h, 1);
    h.click(button);
    let titles = h.app().help.dynamic_titles();
    assert!(titles.contains(&"Button Class"), "Button links: {titles:?}");
    assert!(titles.contains(&"Button Members"));
    assert!(titles.contains(&"Handling Button Events"));

    // The link's own rectangle opens its topic document.
    h.render();
    let canvas = h.app().help.dynamic_canvas();
    let rect = h.widget_rect(canvas).expect("Dynamic Help is laid out");
    let link = h
        .app()
        .help
        .link_rect(rect, "Button Class")
        .expect("the Button Class link");
    h.click(Point::new(
        link.x + link.width / 2,
        link.y + link.height / 2,
    ));
    h.render();
    let active = h.app().help.current_topic().map(str::to_owned);
    assert_eq!(active.as_deref(), Some("button-class"));
}

#[test]
fn dynamic_help_follows_the_editor_word_form() {
    let mut h = harness();
    h.send(Msg::Help(HelpMsg::Show(HelpWindow::Dynamic)));
    let doc = h.app().code_doc;
    h.ui().activate_panel(doc);
    let memo = h.app().code;
    let text = h.ui()[memo].text().to_owned();
    let index = line_start(&text, 7) + 18;
    h.ui()[memo].set_caret(index);
    h.ui()[memo].select(index, index);
    h.focus_widget(memo);
    h.send(Msg::CodeCaret(index));
    assert_eq!(h.app().help.context_label(), "Form");
    let titles = h.app().help.dynamic_titles();
    assert!(titles.contains(&"Form Class"), "Form links: {titles:?}");
    assert!(titles.contains(&"Form Members"));
    h.send(Msg::Help(HelpMsg::Open("form-class")));
    h.render();
    assert_eq!(
        h.app().help.current_topic(),
        Some("form-class"),
        "the Form Class tab is active"
    );
}

#[test]
fn index_narrows_as_the_user_types_and_opens_a_row() {
    let mut h = harness();
    h.send(Msg::Help(HelpMsg::Show(HelpWindow::Index)));
    h.send(Msg::Help(HelpMsg::IndexTyped("Button Class".to_owned())));
    let labels = h.app().help.index_labels();
    assert!(
        labels.iter().any(|label| label == "Button Class"),
        "{labels:?}"
    );
    assert!(
        !labels.iter().any(|label| label == "Docking"),
        "the list narrows: {labels:?}"
    );
    h.press_key(Key::Enter, Modifiers::NONE);
    h.render();
    assert_eq!(
        h.app().help.current_topic(),
        Some("button-class"),
        "the chosen row opens"
    );
}

#[test]
fn search_lists_results_in_the_search_results_window() {
    let mut h = harness();
    h.send(Msg::Help(HelpMsg::Show(HelpWindow::Search)));
    let edit = h.app().help.search_edit();
    h.ui()[edit].set_text("button");
    h.send(Msg::Help(HelpMsg::SearchRun));
    h.render();
    let titles = h.app().help.search_titles();
    assert!(titles.contains(&"Button Class"), "results: {titles:?}");
    assert!(!titles.is_empty(), "the Search Results window has rows");
    let results = h.app().help.results_panel();
    let outer = h.app().outer;
    assert!(
        h.ui()[outer]
            .active_panel_id()
            .is_some_and(|id| id == "help_search_results"),
        "Search Results is the active bottom tool window ({results:?})"
    );
    h.assert_snapshot("workbench_search");
}

#[test]
fn topic_documents_walk_back_and_forward() {
    let mut h = harness();
    h.send(Msg::Help(HelpMsg::Open("button-class")));
    h.send(Msg::Help(HelpMsg::Open("button-members")));
    h.render();
    assert_eq!(h.app().help.current_topic(), Some("button-members"));
    h.send(Msg::Help(HelpMsg::Back));
    h.render();
    assert_eq!(h.app().help.current_topic(), Some("button-class"));
    h.send(Msg::Help(HelpMsg::Forward));
    h.render();
    assert_eq!(h.app().help.current_topic(), Some("button-members"));
}

#[test]
fn dynamic_help_and_a_topic_render_in_every_theme() {
    let mut h = harness();
    h.send(Msg::Help(HelpMsg::Show(HelpWindow::Dynamic)));
    show_designer(&mut h);
    let button = design_point(&mut h, 1);
    h.click(button);
    h.send(Msg::Help(HelpMsg::Open("button-class")));
    for (theme, name) in [
        (ThemeChoice::Classic, "workbench_dynamic_help"),
        (ThemeChoice::Xp, "workbench_dynamic_help_xp"),
        (ThemeChoice::Vista, "workbench_dynamic_help_vista"),
    ] {
        h.send(Msg::Theme(theme));
        h.render();
        h.assert_snapshot(name);
    }
    h.send(Msg::Theme(ThemeChoice::Classic));
}

#[test]
fn contents_filters_the_book_tree_and_opens_a_page() {
    let mut h = harness();
    h.send(Msg::Help(HelpMsg::Show(HelpWindow::Contents)));
    let tree = h.app().help.contents_tree();
    assert!(h.ui()[tree].find("button-class").is_some());
    h.send(Msg::Help(HelpMsg::ContentsFilter(Some(1))));
    assert!(h.ui()[tree].find("button-class").is_some());
    let button = h.ui()[tree].find("button-class").unwrap();
    h.send(Msg::Help(HelpMsg::ContentsPicked(Some(button))));
    h.render();
    assert_eq!(h.app().help.current_topic(), Some("button-class"));
    h.send(Msg::Help(HelpMsg::ContentsFilter(Some(2))));
    assert!(h.ui()[tree].find("button-class").is_none());
    assert!(h.ui()[tree].find("getting-started").is_some());
}
