//! Docking through the real renderer: programmatic docking, drag guides and drops, bottom
//! and document tabs, splitter resizing, closing, save/load, keyboard switching, the silent
//! setters and accessibility.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Bevel, DockHost, DockLayout, DockPanel, DockSide, Handle, Key, Label, Modifiers,
    Panel, Point, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Close(String),
    Activate(String),
    LayoutChanged,
}

struct DockApp {
    log: Vec<Msg>,
    host: Handle<DockHost<Msg>>,
    inspector: Handle<DockPanel>,
    project: Handle<DockPanel>,
    messages: Handle<DockPanel>,
    help: Handle<DockPanel>,
    cpp: Handle<DockPanel>,
}

fn panel_content(title: &str) -> Panel {
    Panel::new()
        .bevel_outer(Bevel::None)
        .caption(title)
        .align(bevel::Align::Client)
}

impl Application for DockApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Docking").position(4, 4).size(620, 440);
        let host = form.add(
            DockHost::new()
                .on_close(|id| Msg::Close(id.to_owned()))
                .on_activate(|id| Msg::Activate(id.to_owned()))
                .on_layout_changed(|| Msg::LayoutChanged),
        );
        let (inspector, inspector_content) = form.ui().dock_tool(
            host,
            DockPanel::new("Object Inspector").id("inspector"),
            DockSide::Left,
            panel_content("Inspector"),
        );
        let (project, _) = form.ui().dock_tool(
            host,
            DockPanel::new("Project Manager").id("project"),
            DockSide::Left,
            panel_content("Project"),
        );
        let (messages, _) = form.ui().dock_tool(
            host,
            DockPanel::new("Messages").id("messages"),
            DockSide::Bottom,
            panel_content("Messages"),
        );
        let (help, _) = form.ui().dock_tool(
            host,
            DockPanel::new("Help").id("help"),
            DockSide::Right,
            panel_content("Help"),
        );
        let (cpp, _cpp_content) = form.ui().dock_document(
            host,
            DockPanel::new("Unit1.cpp").id("cpp"),
            panel_content("Code"),
        );
        form.ui().dock_document(
            host,
            DockPanel::new("Unit1.h").id("header"),
            panel_content("Header"),
        );
        form.ui().add(
            inspector_content,
            Label::new("Properties").bounds(8, 8, 100, 13),
        );
        Self {
            log: Vec::new(),
            host,
            inspector,
            project,
            messages,
            help,
            cpp,
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<DockApp> {
    Harness::new(640, 460).expect("a GPU adapter")
}

fn absolute(harness: &Harness<DockApp>, host: Point) -> Point {
    let rect = harness
        .widget_rect(harness.app().host)
        .expect("the host is laid out");
    rect.origin() + host
}

#[test]
fn programmatic_docking_is_silent_and_moves_panels() {
    let mut h = harness();
    let (host, inspector, messages, cpp) = (
        h.app().host,
        h.app().inspector,
        h.app().messages,
        h.app().cpp,
    );
    assert_eq!(h.ui()[host].panel_side("inspector"), Some(DockSide::Left));
    h.ui().dock_to(inspector, None, DockSide::Right);
    h.ui().close_panel(messages);
    h.ui().activate_panel(cpp);
    h.ui().show_panel(messages);
    assert_eq!(h.ui()[host].panel_side("inspector"), Some(DockSide::Right));
    assert!(
        h.app().log.is_empty(),
        "programmatic setters send no messages"
    );
}

#[test]
fn drag_shows_guides_and_redocks() {
    let mut h = harness();
    let host = h.widget_rect(h.app().host).expect("layout");
    let panel = h.widget_rect(h.app().inspector).expect("layout");
    let from = Point::new(panel.x + 24, panel.y + 8);
    let to = Point::new(host.x + host.width - 40, host.y + host.height / 2);
    h.pointer_move(from);
    h.pointer_down();
    h.pointer_move(Point::new(from.x + 40, from.y + 20));
    h.pointer_move(to);
    let host_widget = h.app().host;
    assert!(h.ui()[host_widget].is_dragging());
    assert!(
        h.ui()[host_widget].drop_rect().is_some(),
        "a drag shows the target rectangle"
    );
    h.assert_snapshot("dock_drag_guides");
    h.pointer_up();
    assert_eq!(
        h.ui()[host_widget].panel_side("inspector"),
        Some(DockSide::Right)
    );
    assert!(h.app().log.contains(&Msg::LayoutChanged));
}

#[test]
fn splitter_drag_resizes_a_zone() {
    let mut h = harness();
    let panel = h.widget_rect(h.app().inspector).expect("layout");
    let before = panel.width;
    let from = Point::new(panel.right() + 1, panel.y + 60);
    h.drag(from, Point::new(from.x + 48, from.y));
    let after = h.widget_rect(h.app().inspector).expect("layout").width;
    assert!(
        after >= before + 40,
        "the left zone grew: {before} -> {after}"
    );
    assert!(h.app().log.contains(&Msg::LayoutChanged));
}

#[test]
fn clicking_close_emits_on_close_and_hides_the_panel() {
    let mut h = harness();
    let (host, inspector) = (h.app().host, h.app().inspector);
    let close = h.ui()[host]
        .close_rect("inspector")
        .expect("the panel has a close button");
    let point = absolute(&h, close.origin()) + Point::new(close.width / 2, close.height / 2);
    h.click(point);
    assert!(h.app().log.contains(&Msg::Close("inspector".to_owned())));
    assert_eq!(h.ui()[host].is_panel_closed("inspector"), Some(true));
    assert!(h.widget_rect(inspector).is_none());
}

#[test]
fn bottom_tabs_activate_a_group_member() {
    let mut h = harness();
    h.render();
    let host = h.app().host;
    let tab = h.ui()[host]
        .tab_rect("project")
        .expect("two left panels have bottom tabs");
    let point = absolute(&h, tab.origin()) + Point::new(tab.width / 2, tab.height / 2);
    h.click(point);
    assert_eq!(
        h.ui()[host].active_panel_id(),
        Some("project"),
        "the clicked tab becomes active"
    );
    assert!(h.app().log.contains(&Msg::Activate("project".to_owned())));
}

#[test]
fn document_tabs_and_ctrl_tab_switch_documents() {
    let mut h = harness();
    let host = h.app().host;
    assert_eq!(
        h.ui()[host].active_document_id(),
        Some("cpp"),
        "the first document is active"
    );
    h.ui().focus(host);
    h.press_key(Key::Tab, Modifiers::CTRL);
    assert_eq!(h.ui()[host].active_document_id(), Some("header"));
    assert!(
        h.ui()[host].tab_rect("cpp").is_some(),
        "document tabs have rects"
    );
    assert!(h.app().log.contains(&Msg::Activate("header".to_owned())));
    h.assert_snapshot("dock_docs");
}

#[test]
fn the_document_strip_has_one_close_button_for_the_active_document() {
    let mut h = harness();
    h.render();
    let host = h.app().host;
    let close = h.ui()[host]
        .document_close_rect()
        .expect("a document strip has a close button");
    let point = absolute(&h, close.origin()) + Point::new(close.width / 2, close.height / 2);
    h.click(point);
    assert!(h.app().log.contains(&Msg::Close("cpp".to_owned())));
    assert_eq!(h.ui()[host].is_panel_closed("cpp"), Some(true));
    assert_eq!(h.ui()[host].active_document_id(), Some("header"));
}

#[test]
fn the_pin_button_toggles_the_pushpin() {
    let mut h = harness();
    h.render();
    let host = h.app().host;
    let pin = h.ui()[host]
        .pin_rect("inspector")
        .expect("the inspector has a pin");
    let point = absolute(&h, pin.origin()) + Point::new(pin.width / 2, pin.height / 2);
    h.click(point);
    assert_eq!(h.ui()[host].is_panel_pinned("inspector"), Some(true));
    h.render();
    h.click(point);
    assert_eq!(h.ui()[host].is_panel_pinned("inspector"), Some(false));
}

#[test]
fn layout_saves_and_loads_round_trip() {
    let mut h = harness();
    let (host, project, help) = (h.app().host, h.app().project, h.app().help);
    h.ui().dock_to(project, None, DockSide::Bottom);
    h.ui().close_panel(help);
    let saved = h.ui().save_dock_layout(host).expect("a host");
    let expected = DockLayout::load(&saved).expect("our own RON loads");
    h.ui().reset_dock_layout(host);
    h.ui().apply_dock_layout(host, &expected);
    let actual = h.ui().dock_layout(host).expect("a host");
    assert_eq!(actual, expected);
    assert_eq!(h.ui()[host].panel_side("project"), Some(DockSide::Bottom));
    assert_eq!(h.ui()[host].is_panel_closed("help"), Some(true));
}

#[test]
fn accessible_roles_and_names() {
    let h = harness();
    let host = h.accessible(h.app().host).expect("host");
    assert_eq!(host.role, bevel::Role::DockHost);
    let panel = h.accessible(h.app().inspector).expect("panel");
    assert_eq!(panel.role, bevel::Role::DockPanel);
    assert_eq!(panel.name, "Object Inspector");
}

#[test]
fn everything_renders_at_2x() {
    let mut h = Harness::<DockApp>::with_scale(640, 460, 2).expect("a GPU adapter");
    h.assert_snapshot("dock_2x");
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn every_theme_paints_tool_captions_and_tabs() {
    let mut h = harness();
    h.assert_snapshot("dock_classic");
    h.ui()
        .set_theme(bevel::Theme::xp().expect("XP is embedded"));
    h.assert_snapshot("dock_xp");
    h.ui()
        .set_theme(bevel::Theme::vista().expect("Vista is embedded"));
    h.assert_snapshot("dock_vista");
}
