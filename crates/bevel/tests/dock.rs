//! Docking through the real renderer: programmatic docking, drag guides and drops, bottom
//! and document tabs, splitter resizing, closing, save/load, keyboard switching, the silent
//! setters and accessibility.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, BadgeKind, Bevel, ComboBox, ComboStyle, DirtyMarker, DockBadge, DockGroupLayout,
    DockHost, DockLayout, DockPanel, DockPanelLayout, DockPanelState, DockSide, DockSizes, Edit,
    FormId, Handle, Key, Label, Memo, Menu, MenuItem, Modifiers, MouseButton, Panel, Point, Rect,
    Ui,
    testing::{Harness, Screenshot, command_modifiers},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Close(String),
    Activate(String),
    TabDoubleClick(String),
    State(String, DockPanelState),
    LayoutChanged,
    AddLazy,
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
        .with_caption(title)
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
                .on_tab_double_click(|id| Msg::TabDoubleClick(id.to_owned()))
                .on_state_changed(|id, state| Msg::State(id.to_owned(), state))
                .on_layout_changed(Msg::LayoutChanged),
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

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        if message == Msg::AddLazy {
            let _ = ui.dock_tool(
                self.host,
                DockPanel::new("Lazy").id("lazy"),
                DockSide::Right,
                panel_content("Lazy"),
            );
        }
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

fn pin_panel(harness: &mut Harness<DockApp>, panel: &str) {
    let host = harness.app().host;
    harness.render();
    let pin = harness.ui()[host]
        .pin_rect(panel)
        .unwrap_or_else(|| panic!("{panel} has a pin"));
    harness.click(absolute(harness, pin.origin()) + Point::new(pin.width / 2, pin.height / 2));
    assert_eq!(
        harness.ui()[host].panel_state(panel),
        Some(DockPanelState::AutoHidden),
        "{panel} collapses to the auto-hide strip"
    );
}

/// The horizontal span of dark (icon and text) pixels inside `rect`, in device pixels.
fn ink_span_x(image: &Screenshot, rect: Rect, scale: i32) -> Option<(i32, i32)> {
    // Inset by one logical pixel so the strip's own edge line does not count as ink.
    let x0 = (rect.x + 1) * scale;
    let x1 = (rect.right() - 1) * scale;
    let y0 = (rect.y + 1) * scale;
    let y1 = (rect.bottom() - 1) * scale;
    let mut min = i32::MAX;
    let mut max = i32::MIN;
    for y in y0.max(0)..y1.min(image.height as i32) {
        for x in x0.max(0)..x1.min(image.width as i32) {
            let [r, g, b, _] = image.pixel(x as u32, y as u32);
            if r < 80 && g < 80 && b < 80 {
                min = min.min(x);
                max = max.max(x);
            }
        }
    }
    (min != i32::MAX).then_some((min, max))
}

/// Checks a horizontal auto-hide tab reserves the full measured caption after its 8 px icon
/// and padding, and that it paints ink across at least that caption's width (not clipped to
/// half the tab).
fn assert_horizontal_tab_fits(
    harness: &mut Harness<DockApp>,
    panel: &str,
    title: &str,
    scale: u32,
) {
    let host = harness.app().host;
    let tab = harness.ui()[host]
        .auto_hide_rect(panel)
        .unwrap_or_else(|| panic!("{panel} has an auto-hide tab"));
    let style = harness.ui().text_style(bevel::TextRole::Ui);
    let measured = harness.ui().text_size(title, style.bold);
    assert!(
        tab.width >= measured.width + 18,
        "{panel}'s tab ({} px) fits its {} px caption plus the icon and padding",
        tab.width,
        measured.width
    );
    let origin = absolute(harness, tab.origin());
    let desktop = Rect::new(origin.x, origin.y, tab.width, tab.height);
    let image = harness.render();
    let (min, max) = ink_span_x(&image, desktop, scale as i32)
        .unwrap_or_else(|| panic!("{panel}'s tab draws its icon and title"));
    let span = max - min + 1;
    assert!(
        span >= measured.width * scale as i32,
        "{panel}'s icon and title span {span} device px, at least the {} px caption",
        measured.width * scale as i32
    );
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
    // The panel's client rect is inset 2 px inside its raised frame; the splitter gap is
    // the 3 px band just beyond the frame.
    let from = Point::new(panel.right() + 3, panel.y + 60);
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
fn inactive_tabs_use_normal_text_and_have_no_trailing_separator() {
    let mut h = harness();
    let host = h.app().host;
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    let image = h.render();
    let desktop = |local: Rect| {
        Rect::new(
            host_rect.x + local.x,
            host_rect.y + local.y,
            local.width,
            local.height,
        )
    };
    let darkest_ink = |rect: Rect| {
        let mut darkest = 0xffu8;
        for y in rect.y.max(0)..rect.bottom().min(image.height as i32) {
            for x in rect.x.max(0)..rect.right().min(image.width as i32) {
                let [r, g, b, _] = image.pixel(x as u32, y as u32);
                darkest = darkest.min(r.min(g).min(b));
            }
        }
        darkest
    };
    // "cpp" is the active document, so the adjacent "header" tab is inactive. Its text
    // is normal button ink, not the grey disabled colour.
    let doc = desktop(h.ui()[host].tab_rect("header").expect("header tab"));
    assert!(
        darkest_ink(doc) < 80,
        "inactive document tab text is normal ink, not gray_text"
    );
    // The last inactive tab has no trailing separator: its right edge is plain face.
    let (x, y) = ((doc.right() - 1) as u32, (doc.y + doc.height / 2) as u32);
    let face = [
        image.pixel((doc.x + 1) as u32, y)[0],
        image.pixel((doc.x + 1) as u32, y)[1],
        image.pixel((doc.x + 1) as u32, y)[2],
        0xff,
    ];
    assert_eq!(
        image.pixel(x, y),
        face,
        "no separator after the last inactive document tab"
    );

    // The left zone's first tab is active, so its last "Project Manager" tab is inactive.
    let zone = desktop(
        h.ui()[host]
            .tab_rect("project")
            .expect("project bottom tab"),
    );
    assert!(
        darkest_ink(zone) < 80,
        "inactive zone tab text is normal ink, not gray_text"
    );
    let y = (zone.y + zone.height / 2) as u32;
    assert_eq!(
        image.pixel((zone.right() - 1) as u32, y),
        image.pixel((zone.x + 2) as u32, y),
        "no separator after the last inactive zone tab"
    );
}

#[test]
fn pinned_panels_have_raised_frames_and_face_gaps_at_1x_and_2x() {
    const FACE: [u8; 4] = [0xd4, 0xd0, 0xc8, 0xff];
    const HIGHLIGHT: [u8; 4] = [0xff, 0xff, 0xff, 0xff];
    const SHADOW: [u8; 4] = [0x80, 0x80, 0x80, 0xff];
    const DARK: [u8; 4] = [0x40, 0x40, 0x40, 0xff];
    for scale in [1i32, 2] {
        let mut h = if scale == 1 {
            Harness::<DockApp>::new(640, 460).expect("a GPU adapter")
        } else {
            Harness::<DockApp>::with_scale(640, 460, 2).expect("a GPU adapter")
        };
        let image = h.render();
        let panel = h
            .widget_rect(h.app().inspector)
            .expect("inspector laid out");
        let pixel = |x: i32, y: i32| image.pixel((x * scale) as u32, (y * scale) as u32);
        // The panel widget occupies the inner rect; its 2 px frame is just outside it.
        let outer_left = panel.x - 2;
        let outer_top = panel.y - 2;
        assert_eq!(
            pixel(outer_left, outer_top),
            HIGHLIGHT,
            "top-left outer edge is white at {scale}x"
        );
        assert_eq!(
            pixel(outer_left + 1, outer_top + 1),
            FACE,
            "top-left inner edge is btnLight/btnFace at {scale}x"
        );
        assert_eq!(
            pixel(panel.right() + 1, panel.bottom() + 1),
            DARK,
            "bottom-right outer edge is 3DDkShadow at {scale}x"
        );
        assert_eq!(
            pixel(panel.right(), panel.bottom()),
            SHADOW,
            "bottom-right inner edge is btnShadow at {scale}x"
        );
        // The 3 px band after the frame is plain button face, with no divider line.
        for offset in 0..3 {
            assert_eq!(
                pixel(panel.right() + 2 + offset, panel.y + 30),
                FACE,
                "splitter gap stays button face at {scale}x (offset {offset})"
            );
        }
        // The document client area has the dark 2 px sunken edge on its top-left.
        let doc = h.widget_rect(h.app().cpp).expect("document laid out");
        assert_eq!(pixel(doc.x - 2, doc.y - 2), SHADOW, "doc outer sunken edge");
        assert_eq!(
            pixel(doc.x - 1, doc.y - 1),
            DARK,
            "doc inner sunken edge at {scale}x"
        );
    }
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
fn widget_rects_are_window_relative_and_match_the_desktop() {
    let mut h = harness();
    h.render();
    let host = h.app().host;
    let form = h.ui().form_of(host).expect("the host is in a form");
    let outer = h.form_rect(form).expect("the form is laid out");
    let window = h.ui().widget_rect(host).expect("the host is laid out");
    let desktop = h.widget_rect(host).expect("the host is laid out");
    // The window rectangle is the desktop one minus where the form's window sits: its origin
    // is the outer top-left corner, which is what desktop-drive clicks from.
    assert_eq!(desktop.x, outer.x + window.x);
    assert_eq!(desktop.y, outer.y + window.y);
    assert_eq!(desktop.width, window.width);
    assert_eq!(desktop.height, window.height);
    let pin = h.ui()[host]
        .pin_rect("inspector")
        .expect("the inspector has a pin");
    let centre = Point::new(
        outer.x + window.x + pin.x + pin.width / 2,
        outer.y + window.y + pin.y + pin.height / 2,
    );
    h.click(centre);
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::AutoHidden),
        "the centre of the logged pin rectangle is on the pin"
    );
}

#[test]
fn the_pin_button_collapses_the_pane_to_an_auto_hide_tab() {
    let mut h = harness();
    h.render();
    let host = h.app().host;
    let pin = h.ui()[host]
        .pin_rect("inspector")
        .expect("the inspector has a pin");
    let point = absolute(&h, pin.origin()) + Point::new(pin.width / 2, pin.height / 2);
    h.click(point);
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::AutoHidden)
    );
    assert_eq!(h.ui()[host].is_panel_pinned("inspector"), Some(false));
    assert!(
        h.ui()[host].auto_hide_rect("inspector").is_some(),
        "the pane gets an edge tab"
    );
    assert!(h.app().log.contains(&Msg::State(
        "inspector".to_owned(),
        DockPanelState::AutoHidden
    )));
    h.assert_snapshot("dock_autohide");

    // Hovering the tab starts a short timer; firing it opens the flyout over the client.
    let tab = h.ui()[host].auto_hide_rect("inspector").expect("tab");
    h.pointer_move(absolute(&h, tab.origin()) + Point::new(tab.width / 2, tab.height / 2));
    assert!(!h.ui()[host].is_flyout_open("inspector"));
    h.run_timers();
    assert!(
        h.ui()[host].is_flyout_open("inspector"),
        "the hover delay opens the flyout"
    );
    h.assert_snapshot("dock_flyout");

    // The pin in the flyout's caption docks it again.
    let pin = h.ui()[host]
        .pin_rect("inspector")
        .expect("flyout caption pin");
    let point = absolute(&h, pin.origin()) + Point::new(pin.width / 2, pin.height / 2);
    h.click(point);
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::Docked)
    );
    assert!(h.ui()[host].is_panel_pinned("inspector").unwrap());
}

#[test]
fn a_flyout_hides_after_the_pointer_leaves_and_on_escape() {
    let mut h = harness();
    let host = h.app().host;
    let pin = h.ui()[host].pin_rect("inspector").expect("pin");
    h.click(absolute(&h, pin.origin()) + Point::new(pin.width / 2, pin.height / 2));
    let tab = h.ui()[host].auto_hide_rect("inspector").expect("tab");
    h.pointer_move(absolute(&h, tab.origin()) + Point::new(tab.width / 2, tab.height / 2));
    h.run_timers();
    assert!(h.ui()[host].is_flyout_open("inspector"));
    // Moving away from the flyout starts the hide delay; it is still open until it fires.
    h.pointer_move(Point::new(5, 5));
    assert!(h.ui()[host].is_flyout_open("inspector"));
    h.run_timers();
    assert!(!h.ui()[host].is_flyout_open("inspector"));

    // And Esc closes an open flyout at once.
    h.pointer_move(absolute(&h, tab.origin()) + Point::new(tab.width / 2, tab.height / 2));
    h.run_timers();
    assert!(h.ui()[host].is_flyout_open("inspector"));
    h.ui().focus(host);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[host].is_flyout_open("inspector"));
}

#[test]
fn programmatic_floating_is_silent_and_creates_a_tool_window() {
    let mut h = harness();
    let (host, inspector) = (h.app().host, h.app().inspector);
    h.ui().float(inspector, Rect::new(120, 60, 240, 260));
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::Floating)
    );
    assert_eq!(h.ui()[host].panel_side("inspector"), Some(DockSide::Float));
    let form = h.ui().floating_form(inspector).expect("a tool window");
    h.render();
    assert!(h.form_rect(form).is_some());
    assert!(
        h.app().log.is_empty(),
        "programmatic float sends no message"
    );
    h.ui().redock(inspector);
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::Docked)
    );
    assert!(h.ui().floating_form(inspector).is_none());
    assert!(h.app().log.is_empty());

    // Closing a floating pane keeps its widgets alive for View → Show, which floats it
    // again.
    h.ui().float(inspector, Rect::new(100, 40, 230, 250));
    h.render();
    h.ui().close_panel(inspector);
    h.render();
    assert_eq!(h.ui()[host].is_panel_closed("inspector"), Some(true));
    assert!(h.ui().floating_form(inspector).is_none());
    h.ui().show_panel(inspector);
    h.render();
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::Floating)
    );
    assert!(h.ui().floating_form(inspector).is_some());
    assert!(h.app().log.is_empty());
}

#[test]
fn double_clicking_a_caption_floats_and_redocks_the_pane() {
    let mut h = harness();
    let (host, inspector) = (h.app().host, h.app().inspector);
    let rect = h.widget_rect(inspector).expect("layout");
    let caption = Point::new(rect.x + 40, rect.y + 6);
    h.double_click(caption);
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::Floating)
    );
    assert!(h.app().log.contains(&Msg::State(
        "inspector".to_owned(),
        DockPanelState::Floating
    )));
    let form = h.ui().floating_form(inspector).expect("a tool window");
    let outer = h
        .form_rect(form)
        .expect("the tool window is on the desktop");
    // Double-click its title bar to dock it again.
    h.double_click(Point::new(outer.x + 30, outer.y + 6));
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::Docked)
    );
    assert!(
        h.app()
            .log
            .contains(&Msg::State("inspector".to_owned(), DockPanelState::Docked))
    );
}

#[test]
fn programmatic_auto_hide_collapses_and_restores_a_pane() {
    let mut h = harness();
    let host = h.app().host;
    let messages = h.app().messages;
    assert!(h.ui().set_panel_auto_hidden(messages, true));
    h.render();
    assert_eq!(
        h.ui()[host].panel_state("messages"),
        Some(DockPanelState::AutoHidden)
    );
    assert_eq!(h.ui()[host].is_panel_pinned("messages"), Some(false));
    assert!(
        h.ui()[host].auto_hide_rect("messages").is_some(),
        "auto-hidden bottom pane has an edge tab"
    );
    assert!(!h.ui().set_panel_auto_hidden(messages, true), "idempotent");
    assert!(h.ui().set_panel_auto_hidden(messages, false));
    h.render();
    assert_eq!(
        h.ui()[host].panel_state("messages"),
        Some(DockPanelState::Docked)
    );
    assert_eq!(h.ui()[host].panel_side("messages"), Some(DockSide::Bottom));
    assert_eq!(h.ui()[host].is_panel_pinned("messages"), Some(true));
    assert!(!h.ui().set_panel_auto_hidden(messages, false), "idempotent");
    // Programmatic activation also brings an auto-hidden pane back.
    assert!(h.ui().set_panel_auto_hidden(messages, true));
    h.render();
    h.ui().activate_panel(messages);
    h.render();
    assert_eq!(
        h.ui()[host].panel_state("messages"),
        Some(DockPanelState::Docked),
        "activate_panel docks an auto-hidden pane"
    );
    assert_eq!(h.ui()[host].is_panel_active("messages"), Some(true));
}

#[test]
fn bottom_auto_hide_tabs_fit_their_captions_at_1x_and_2x() {
    for scale in [1u32, 2] {
        let mut h = if scale == 1 {
            Harness::<DockApp>::new(640, 460).expect("a GPU adapter")
        } else {
            Harness::<DockApp>::with_scale(640, 460, scale).expect("a GPU adapter")
        };
        let host = h.app().host;
        pin_panel(&mut h, "messages");
        let host_rect = h.widget_rect(host).expect("the host is laid out");
        let tab = h.ui()[host]
            .auto_hide_rect("messages")
            .expect("bottom auto-hide tab");
        assert!(
            tab.y > host_rect.height * 3 / 4,
            "the tab sits on the bottom strip: {tab:?} in {host_rect:?}"
        );
        assert_horizontal_tab_fits(&mut h, "messages", "Messages", scale);
    }
}

#[test]
fn top_auto_hide_tab_fits_its_caption() {
    let mut h = harness();
    let (host, messages) = (h.app().host, h.app().messages);
    h.ui().set_panel_caption(messages, "Problems");
    h.ui().dock_to(messages, None, DockSide::Top);
    h.render();
    pin_panel(&mut h, "messages");
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    let tab = h.ui()[host]
        .auto_hide_rect("messages")
        .expect("top auto-hide tab");
    assert!(
        tab.y < host_rect.height / 4,
        "the tab sits on the top strip: {tab:?} in {host_rect:?}"
    );
    assert_horizontal_tab_fits(&mut h, "messages", "Problems", 1);
}

#[test]
fn multiple_horizontal_auto_hide_tabs_fit_without_overlapping() {
    let mut h = harness();
    let (host, project, messages) = (h.app().host, h.app().project, h.app().messages);
    h.ui().dock_to(project, None, DockSide::Bottom);
    h.render();
    h.ui().activate_panel(project);
    h.render();
    pin_panel(&mut h, "project");
    h.ui().activate_panel(messages);
    h.render();
    pin_panel(&mut h, "messages");
    let project_tab = h.ui()[host]
        .auto_hide_rect("project")
        .expect("project's bottom tab");
    let messages_tab = h.ui()[host]
        .auto_hide_rect("messages")
        .expect("messages' bottom tab");
    let (left, right) = if project_tab.x <= messages_tab.x {
        (project_tab, messages_tab)
    } else {
        (messages_tab, project_tab)
    };
    assert!(
        left.right() <= right.x,
        "the two bottom tabs do not overlap: {left:?}, {right:?}"
    );
    assert_horizontal_tab_fits(&mut h, "project", "Project Manager", 1);
    assert_horizontal_tab_fits(&mut h, "messages", "Messages", 1);
}

#[test]
fn long_horizontal_auto_hide_titles_fit_or_ellipsize_only_when_too_short() {
    let mut h = harness();
    let (host, messages) = (h.app().host, h.app().messages);
    let long_title = "Output Window Caption";
    h.ui().set_panel_caption(messages, long_title);
    h.render();
    pin_panel(&mut h, "messages");
    let style = h.ui().text_style(bevel::TextRole::Ui);
    let measured = h.ui().text_size(long_title, style.bold);
    let tab = h.ui()[host]
        .auto_hide_rect("messages")
        .expect("long bottom tab");
    assert_eq!(
        tab.width,
        measured.width + 18,
        "a title that fits keeps its full measured width"
    );
    assert_horizontal_tab_fits(&mut h, "messages", long_title, 1);

    // A title wider than the whole strip is clipped to the available strip length (and
    // ellipsized in paint) instead of dropping the tab.
    let too_long = "A very long tool window caption ".repeat(8);
    h.ui().set_panel_caption(messages, &too_long);
    h.render();
    let full_measured = h.ui().text_size(&too_long, style.bold);
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    let tab = h.ui()[host]
        .auto_hide_rect("messages")
        .expect("overlong title still has a tab");
    assert!(
        tab.width < full_measured.width + 18,
        "the overlong tab is limited to the strip"
    );
    assert!(
        tab.width <= host_rect.width - 4,
        "the tab stays within the host strip: {tab:?} in {host_rect:?}"
    );
    assert!(tab.width >= 18, "the tab still fits its icon and padding");
}

#[test]
fn horizontal_auto_hide_tabs_hit_test_hover_and_click() {
    let mut h = harness();
    let host = h.app().host;
    pin_panel(&mut h, "messages");
    let tab = h.ui()[host]
        .auto_hide_rect("messages")
        .expect("bottom auto-hide tab");
    // Use the far right end of the tab so the hit rect must cover the full caption width.
    let point = absolute(&h, Point::new(tab.right() - 3, tab.y + tab.height / 2));
    h.pointer_move(point);
    assert!(!h.ui()[host].is_flyout_open("messages"));
    h.run_timers();
    assert!(
        h.ui()[host].is_flyout_open("messages"),
        "hovering the right end of the tab opens the flyout"
    );
    h.click(point);
    assert!(
        !h.ui()[host].is_flyout_open("messages"),
        "clicking the open tab closes its flyout"
    );
    h.click(point);
    assert!(
        h.ui()[host].is_flyout_open("messages"),
        "clicking the right end of the tab opens its flyout"
    );
}

#[test]
fn bottom_auto_hide_strip_renders_its_full_caption() {
    let mut h = harness();
    let messages = h.app().messages;
    h.ui().set_panel_caption(messages, "Problems");
    h.render();
    pin_panel(&mut h, "messages");
    assert_horizontal_tab_fits(&mut h, "messages", "Problems", 1);
    h.assert_snapshot("dock_autohide_bottom");
}

#[test]
fn right_edge_auto_hide_tabs_rotate_their_titles() {
    let mut h = harness();
    let host = h.app().host;
    let pin = h.ui()[host].pin_rect("help").expect("help has a pin");
    h.click(absolute(&h, pin.origin()) + Point::new(pin.width / 2, pin.height / 2));
    assert_eq!(
        h.ui()[host].panel_state("help"),
        Some(DockPanelState::AutoHidden)
    );
    assert!(
        h.ui()[host].auto_hide_rect("help").is_some(),
        "the right edge gets a strip tab"
    );
    h.assert_snapshot("dock_autohide_right");
}

#[test]
fn rotated_auto_hide_labels_render_at_2x() {
    let mut h = Harness::<DockApp>::with_scale(640, 460, 2).expect("a GPU adapter");
    let host = h.app().host;
    for name in ["inspector", "help"] {
        let pin = h.ui()[host]
            .pin_rect(name)
            .unwrap_or_else(|| panic!("{name} has a pin"));
        h.click(absolute(&h, pin.origin()) + Point::new(pin.width / 2, pin.height / 2));
    }
    h.assert_snapshot("dock_autohide_2x");
}

#[test]
fn dragging_a_caption_out_floats_and_dragging_back_docks() {
    let mut h = harness();
    let (host, inspector) = (h.app().host, h.app().inspector);
    let rect = h.widget_rect(inspector).expect("layout");
    let from = Point::new(rect.x + 40, rect.y + 6);
    // Outside the dock host but inside the main window: to the right of the host.
    let outside = Point::new(h.widget_rect(host).unwrap().right() + 12, rect.y + 60);
    h.pointer_move(from);
    h.pointer_down();
    h.pointer_move(Point::new(from.x + 30, from.y + 10));
    h.pointer_move(outside);
    assert!(h.ui()[host].is_dragging());
    h.pointer_up();
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::Floating),
        "a drop outside the host floats the pane"
    );
    let form = h.ui().floating_form(inspector).expect("a tool window");
    let outer = h.form_rect(form).expect("on the desktop");
    // Drag its frame caption over the host's right edge: guides show and it docks.
    let host_rect = h.widget_rect(host).unwrap();
    let start = Point::new(outer.x + 30, outer.y + 6);
    let target = Point::new(host_rect.right() - 40, host_rect.y + host_rect.height / 2);
    h.pointer_move(start);
    h.pointer_down();
    h.pointer_move(Point::new(start.x - 20, start.y + 10));
    h.pointer_move(target);
    assert!(
        h.ui()[host].drop_rect().is_some(),
        "a floating caption drag shows the host's guides"
    );
    h.pointer_up();
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::Docked)
    );
    assert_eq!(h.ui()[host].panel_side("inspector"), Some(DockSide::Right));
}

#[test]
fn floating_and_auto_hidden_state_survive_the_layout_round_trip() {
    let mut h = harness();
    let (host, inspector, _project) = (h.app().host, h.app().inspector, h.app().project);
    h.ui().float(inspector, Rect::new(140, 50, 230, 250));
    let pin = h.ui()[host].pin_rect("project").expect("pin");
    h.click(absolute(&h, pin.origin()) + Point::new(pin.width / 2, pin.height / 2));
    h.render();
    let saved = h.ui().save_dock_layout(host).expect("a host");
    let expected = DockLayout::load(&saved).expect("our own RON loads");
    let floating = expected
        .panels
        .iter()
        .find(|panel| panel.id == "inspector")
        .and_then(|panel| panel.floating)
        .expect("the floating rectangle is saved");
    assert_eq!(floating.width, 230);
    h.ui().reset_dock_layout(host);
    h.ui().apply_dock_layout(host, &expected);
    let actual = h.ui().dock_layout(host).expect("a host");
    assert_eq!(actual, expected);
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::Floating)
    );
    assert_eq!(
        h.ui()[host].panel_state("project"),
        Some(DockPanelState::AutoHidden)
    );
}

#[test]
fn a_saved_layout_restores_a_lazily_created_panel_when_it_is_added() {
    let mut h = harness();
    let host = h.app().host;
    let mut layout = h.ui().dock_layout(host).expect("a host");
    let group = layout
        .groups
        .iter()
        .filter(|group| group.side == DockSide::Right)
        .map(|group| group.group.saturating_add(1))
        .max()
        .unwrap_or(0);
    layout.groups.push(DockGroupLayout {
        side: DockSide::Right,
        group,
        weight: 2,
        active: false,
    });
    layout.panels.push(DockPanelLayout {
        id: "lazy".to_owned(),
        side: DockSide::Right,
        document: false,
        closed: false,
        active: true,
        order: 0,
        group,
        floating: None,
        auto_hidden: false,
        pinned: false,
    });
    h.ui().apply_dock_layout(host, &layout);
    assert_eq!(h.ui()[host].panel_side("lazy"), None);
    h.send(Msg::AddLazy);
    h.render();
    assert_eq!(h.ui()[host].panel_side("lazy"), Some(DockSide::Right));
    assert_eq!(
        h.ui()[host].panel_state("lazy"),
        Some(DockPanelState::Docked)
    );
    assert_eq!(h.ui()[host].is_panel_active("lazy"), Some(true));
    assert_eq!(h.ui()[host].is_panel_closed("lazy"), Some(false));
}

#[test]
fn floating_panes_redock_to_their_saved_side_after_restore() {
    let mut h = harness();
    let (host, help) = (h.app().host, h.app().help);
    h.ui().float(help, Rect::new(140, 50, 230, 250));
    let saved = h.ui().save_dock_layout(host).expect("a host");
    let expected = DockLayout::load(&saved).expect("our own RON loads");
    h.ui().reset_dock_layout(host);
    h.ui().apply_dock_layout(host, &expected);
    assert_eq!(
        h.ui()[host].panel_state("help"),
        Some(DockPanelState::Floating)
    );
    h.ui().redock(help);
    assert_eq!(h.ui()[host].panel_side("help"), Some(DockSide::Right));
}

#[test]
fn a_phase_one_layout_string_still_loads() {
    let text = r#"(
        panels: [
            (id: "inspector", side: Left, document: false, closed: false, active: true, order: 0),
            (id: "cpp", side: Centre, document: true, closed: false, active: true, order: 0),
        ],
        sizes: (left: 210, right: 220, top: 160, bottom: 150),
    )"#;
    let layout = DockLayout::load(text).expect("phase 1 RON loads");
    assert!(layout.panels.iter().all(|panel| panel.floating.is_none()));
    assert!(layout.panels.iter().all(|panel| !panel.auto_hidden));
    let mut h = harness();
    let host = h.app().host;
    h.ui().apply_dock_layout(host, &layout);
    assert_eq!(h.ui()[host].panel_side("inspector"), Some(DockSide::Left));
    assert_eq!(
        h.ui()[host].panel_state("inspector"),
        Some(DockPanelState::Docked)
    );
}

#[test]
fn f6_cycles_the_visible_panes() {
    let mut h = harness();
    let host = h.app().host;
    h.ui().focus(host);
    let first = h.ui()[host].active_panel_id().map(str::to_owned);
    h.press_key(Key::F(6), Modifiers::NONE);
    let second = h.ui()[host].active_panel_id().map(str::to_owned);
    assert_ne!(first, second, "F6 moves to another pane");
    h.press_key(Key::F(6), Modifiers::SHIFT);
    assert_eq!(h.ui()[host].active_panel_id().map(str::to_owned), first);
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
        .set_theme(bevel::Theme::try_xp().expect("XP is embedded"));
    h.assert_snapshot("dock_xp");
    h.ui()
        .set_theme(bevel::Theme::try_vista().expect("Vista is embedded"));
    h.assert_snapshot("dock_vista");
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn floating_and_auto_hide_render_in_every_theme() {
    let mut h = harness();
    let (host, inspector, _project) = (h.app().host, h.app().inspector, h.app().project);
    h.ui().float(inspector, Rect::new(130, 55, 240, 260));
    h.render();
    h.assert_snapshot("dock_floating_classic");
    h.ui()
        .set_theme(bevel::Theme::try_xp().expect("XP is embedded"));
    h.assert_snapshot("dock_floating_xp");
    h.ui()
        .set_theme(bevel::Theme::try_vista().expect("Vista is embedded"));
    h.assert_snapshot("dock_floating_vista");

    // Auto-hide strip and flyout in each theme.
    let pin = h.ui()[host].pin_rect("project").expect("pin");
    let point = absolute(&h, pin.origin()) + Point::new(pin.width / 2, pin.height / 2);
    h.click(point);
    let tab = h.ui()[host].auto_hide_rect("project").expect("tab");
    h.pointer_move(absolute(&h, tab.origin()) + Point::new(tab.width / 2, tab.height / 2));
    h.run_timers();
    assert!(h.ui()[host].is_flyout_open("project"));
    h.ui().set_theme(bevel::Theme::classic());
    h.assert_snapshot("dock_flyout_classic");
    h.ui()
        .set_theme(bevel::Theme::try_xp().expect("XP is embedded"));
    h.assert_snapshot("dock_flyout_xp");
    h.ui()
        .set_theme(bevel::Theme::try_vista().expect("Vista is embedded"));
    h.assert_snapshot("dock_flyout_vista");
}

#[test]
fn floating_windows_render_at_2x() {
    let mut h = Harness::<DockApp>::with_scale(640, 460, 2).expect("a GPU adapter");
    let inspector = h.app().inspector;
    h.ui().float(inspector, Rect::new(130, 55, 240, 260));
    h.assert_snapshot("dock_floating_2x");
}

#[test]
fn a_zone_holds_stacked_groups_with_a_splitter() {
    let mut h = harness();
    let (host, inspector, project) = (h.app().host, h.app().inspector, h.app().project);
    h.ui().dock_new_group(project, DockSide::Left);
    h.render();
    let inspector_rect = h.widget_rect(inspector).expect("the first group");
    let project_rect = h.widget_rect(project).expect("the second group");
    assert!(
        inspector_rect.bottom() < project_rect.y,
        "the left groups are stacked with a splitter between"
    );
    assert_eq!(
        h.ui()[host]
            .layout()
            .groups
            .iter()
            .filter(|group| group.side == DockSide::Left)
            .count(),
        2
    );
    assert_eq!(h.ui()[host].active_panel_id(), Some("project"));

    // Drag the group splitter down: the first group grows, the second shrinks.
    let before = inspector_rect.height;
    let from = Point::new(inspector_rect.x + 10, inspector_rect.bottom() + 3);
    h.drag(from, Point::new(from.x, from.y + 36));
    let after = h.widget_rect(inspector).expect("still laid out").height;
    assert!(
        after >= before + 30,
        "the group splitter resized the groups: {before} -> {after}"
    );
    assert!(h.app().log.contains(&Msg::LayoutChanged));
}

#[test]
fn dropping_on_a_group_edge_creates_a_new_group() {
    let mut h = harness();
    let (host, help) = (h.app().host, h.app().help);
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    let help_rect = h.widget_rect(help).expect("the help pane is laid out");
    let from = Point::new(help_rect.x + 40, help_rect.y + 6);
    let to = Point::new(host_rect.x + 20, host_rect.bottom() - 8);
    h.pointer_move(from);
    h.pointer_down();
    h.pointer_move(Point::new(from.x - 30, from.y + 10));
    h.pointer_move(to);
    assert!(
        h.ui()[host].drop_rect().is_some(),
        "the group edge shows a drop guide"
    );
    h.pointer_up();
    assert_eq!(h.ui()[host].panel_side("help"), Some(DockSide::Left));
    assert_eq!(
        h.ui()[host]
            .layout()
            .groups
            .iter()
            .filter(|group| group.side == DockSide::Left)
            .count(),
        2,
        "the drop created a second left group"
    );
    assert!(h.app().log.contains(&Msg::LayoutChanged));

    // Closing the only pane of the new group removes the group.
    h.ui().close_panel(help);
    assert_eq!(
        h.ui()[host]
            .layout()
            .groups
            .iter()
            .filter(|group| group.side == DockSide::Left)
            .count(),
        1,
        "an empty group disappears"
    );
}

#[test]
fn groups_survive_the_layout_round_trip_and_weights() {
    let mut h = harness();
    let (host, project) = (h.app().host, h.app().project);
    h.ui().dock_new_group(project, DockSide::Left);
    let mut saved = h.ui().dock_layout(host).expect("a host");
    for group in &mut saved.groups {
        if group.side == DockSide::Left {
            group.weight = if group.group == 0 { 40 } else { 60 };
        }
    }
    h.ui().apply_dock_layout(host, &saved);
    h.render();
    let first = h
        .widget_rect(h.app().inspector)
        .expect("first group")
        .height;
    let second = h.widget_rect(project).expect("second group").height;
    assert!(
        second > first,
        "the 40/60 weights survive: {first} vs {second}"
    );
    let round_trip = h.ui().dock_layout(host).expect("a host");
    assert_eq!(round_trip, saved);
    h.ui().reset_dock_layout(host);
    h.ui().apply_dock_layout(host, &saved);
    assert_eq!(h.ui().dock_layout(host), Some(saved));
}

#[test]
fn an_old_layout_puts_panels_in_one_group() {
    let text = r#"(
        panels: [
            (id: "inspector", side: Left, document: false, closed: false, active: true, order: 0),
            (id: "project", side: Left, document: false, closed: false, active: false, order: 1),
        ],
        sizes: (left: 210, right: 220, top: 160, bottom: 150),
    )"#;
    let layout = DockLayout::load(text).expect("an old layout loads");
    assert!(layout.groups.is_empty(), "old layouts have no group list");
    let mut h = harness();
    let host = h.app().host;
    h.ui().apply_dock_layout(host, &layout);
    let applied = h.ui().dock_layout(host).expect("a host");
    assert_eq!(
        applied
            .groups
            .iter()
            .filter(|group| group.side == DockSide::Left)
            .count(),
        1
    );
}

#[test]
fn f6_visits_every_group() {
    let mut h = harness();
    let (host, project) = (h.app().host, h.app().project);
    h.ui().dock_new_group(project, DockSide::Left);
    h.ui().focus(host);
    let mut seen = Vec::new();
    for _ in 0..10 {
        if let Some(id) = h.ui()[host].active_panel_id().map(str::to_owned) {
            seen.push(id);
        }
        h.press_key(Key::F(6), Modifiers::NONE);
    }
    for id in ["inspector", "project", "help", "messages"] {
        assert!(
            seen.iter().any(|seen| seen == id),
            "F6 visited {id}: {seen:?}"
        );
    }
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn renders_two_groups_in_every_theme() {
    let mut h = harness();
    let project = h.app().project;
    h.ui().dock_new_group(project, DockSide::Left);
    h.assert_snapshot("dock_groups_classic");
    h.ui()
        .set_theme(bevel::Theme::try_xp().expect("XP is embedded"));
    h.assert_snapshot("dock_groups_xp");
    h.ui()
        .set_theme(bevel::Theme::try_vista().expect("Vista is embedded"));
    h.assert_snapshot("dock_groups_vista");
}

#[test]
fn closing_and_reopening_a_pane_restores_its_group() {
    let mut h = harness();
    let (host, project) = (h.app().host, h.app().project);
    h.ui().dock_new_group(project, DockSide::Left);
    h.ui().close_panel(project);
    assert_eq!(h.ui()[host].is_panel_closed("project"), Some(true));
    h.ui().show_panel(project);
    h.render();
    let inspector = h.widget_rect(h.app().inspector).expect("the first group");
    let project = h.widget_rect(project).expect("the restored group");
    assert!(
        project.y > inspector.bottom(),
        "the reopened pane returns below the first group, not into its tabs"
    );
    assert_eq!(
        h.ui()[host]
            .layout()
            .groups
            .iter()
            .filter(|group| group.side == DockSide::Left)
            .count(),
        2
    );
}

// --- Document-strip features: reorder, dirty marker, overflow list, MRU, middle-click ---

#[derive(Debug, Clone, PartialEq)]
enum TabMsg {
    Close(String),
    Activate(String),
    Order(Vec<String>),
    TabPin(String),
    LayoutChanged,
}

struct TabApp {
    log: Vec<TabMsg>,
    host: Handle<DockHost<TabMsg>>,
    docs: Vec<Handle<DockPanel>>,
}

impl Application for TabApp {
    type Message = TabMsg;

    fn init(ui: &mut Ui<TabMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Tabs").position(4, 4).size(620, 440);
        let host = form.add(
            DockHost::new()
                .with_dirty_marker(DirtyMarker::Star)
                .active_files_menu(true)
                .tab_close_buttons(true)
                .middle_click_closes(true)
                .on_close(|id| TabMsg::Close(id.to_owned()))
                .on_activate(|id| TabMsg::Activate(id.to_owned()))
                .on_tab_pin_clicked(|id| TabMsg::TabPin(id.to_owned()))
                .on_document_order_changed(|order| {
                    TabMsg::Order(order.iter().map(|id| (*id).to_owned()).collect())
                })
                .on_layout_changed(TabMsg::LayoutChanged),
        );
        let mut docs = Vec::new();
        for index in 0..9 {
            let title = format!("Document_{index:02}.cpp");
            let (panel, _) = form.ui().dock_document(
                host,
                DockPanel::new(title.clone()).id(format!("doc{index}")),
                panel_content(&title),
            );
            docs.push(panel);
        }
        Self {
            log: Vec::new(),
            host,
            docs,
        }
    }

    fn update(&mut self, message: TabMsg, _ui: &mut Ui<TabMsg>) {
        self.log.push(message);
    }
}

fn tab_harness() -> Harness<TabApp> {
    Harness::new(640, 460).expect("a GPU adapter")
}

fn tab_absolute(harness: &Harness<TabApp>, host: Point) -> Point {
    let rect = harness
        .widget_rect(harness.app().host)
        .expect("the host is laid out");
    rect.origin() + host
}

#[test]
fn dragging_a_document_tab_reorders_past_the_threshold_and_reports_the_order() {
    let mut h = tab_harness();
    h.render();
    let host = h.app().host;
    let first = h.ui()[host].tab_rect("doc0").expect("the first tab");
    let second = h.ui()[host].tab_rect("doc1").expect("the second tab");
    let start = tab_absolute(
        &h,
        Point::new(first.x + first.width / 2, first.y + first.height / 2),
    );

    h.pointer_move(start);
    h.pointer_down();
    // Two pixels is below SM_CXDRAG (4): the order must not change yet.
    h.pointer_move(start + Point::new(2, 0));
    assert_eq!(h.ui()[host].document_order()[..2], ["doc0", "doc1"]);

    // Cross the second tab's midpoint: the tabs reorder live.
    let midpoint = second.x + second.width / 2;
    let across = tab_absolute(&h, Point::new(midpoint + 4, first.y + first.height / 2));
    h.pointer_move(across);
    assert_eq!(
        h.ui()[host].document_order()[..2],
        ["doc1", "doc0"],
        "dragging right past the midpoint swaps the two tabs"
    );
    h.pointer_up();
    assert!(
        h.app().log.contains(&TabMsg::Order(vec![
            "doc1".to_owned(),
            "doc0".to_owned(),
            "doc2".to_owned(),
            "doc3".to_owned(),
            "doc4".to_owned(),
            "doc5".to_owned(),
            "doc6".to_owned(),
            "doc7".to_owned(),
            "doc8".to_owned(),
        ])),
        "the user action reports the new order"
    );
    assert!(h.app().log.contains(&TabMsg::LayoutChanged));
}

#[test]
fn dragging_a_document_tab_out_of_the_strip_docks_it_as_a_tool() {
    let mut h = tab_harness();
    h.render();
    let host = h.app().host;
    let tab = h.ui()[host].tab_rect("doc0").expect("the first tab");
    let start = tab_absolute(
        &h,
        Point::new(tab.x + tab.width / 2, tab.y + tab.height / 2),
    );
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    let target = Point::new(host_rect.x + 60, host_rect.y + host_rect.height / 2);
    h.drag(start, target);
    assert_eq!(
        h.ui()[host].panel_side("doc0"),
        Some(DockSide::Left),
        "leaving the strip vertically falls back to the ordinary dock drag"
    );
}

#[test]
fn escape_cancels_a_document_reorder() {
    let mut h = tab_harness();
    h.render();
    let host = h.app().host;
    let first = h.ui()[host].tab_rect("doc0").expect("the first tab");
    let second = h.ui()[host].tab_rect("doc1").expect("the second tab");
    let start = tab_absolute(
        &h,
        Point::new(first.x + first.width / 2, first.y + first.height / 2),
    );
    h.pointer_move(start);
    h.pointer_down();
    let across = tab_absolute(
        &h,
        Point::new(second.x + second.width / 2 + 4, first.y + first.height / 2),
    );
    h.pointer_move(across);
    assert_eq!(h.ui()[host].document_order()[..2], ["doc1", "doc0"]);

    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(
        h.ui()[host].document_order()[..2],
        ["doc0", "doc1"],
        "Escape puts the tab back where it started"
    );
    h.pointer_up();
    assert!(
        !h.app()
            .log
            .iter()
            .any(|message| matches!(message, TabMsg::Order(_))),
        "a cancelled reorder sends no message"
    );
}

#[test]
fn the_dirty_marker_appends_a_star_only_for_the_star_style() {
    let mut h = tab_harness();
    let host = h.app().host;
    let doc = h.app().docs[0];
    h.ui().set_dirty(doc, true);
    assert_eq!(h.ui()[host].is_panel_dirty("doc0"), Some(true));
    assert_eq!(
        h.ui()[host].document_caption("doc0").as_deref(),
        Some("Document_00.cpp *")
    );
    h.ui().set_dirty(doc, false);
    assert_eq!(
        h.ui()[host].document_caption("doc0").as_deref(),
        Some("Document_00.cpp")
    );

    // The default host (Bevel Studio) has no marker.
    let mut classic = harness();
    let (dock, cpp) = (classic.app().host, classic.app().cpp);
    classic.ui().set_dirty(cpp, true);
    assert_eq!(
        classic.ui()[dock].document_caption("cpp").as_deref(),
        Some("Unit1.cpp"),
        "the C++Builder host shows no modified marker"
    );
    assert_eq!(classic.ui()[dock].is_panel_dirty("cpp"), Some(true));
}

#[test]
fn the_active_files_menu_activates_a_hidden_document_and_scrolls_to_it() {
    let mut h = tab_harness();
    h.render();
    let host = h.app().host;
    assert!(
        h.ui()[host].tab_rect("doc8").is_none(),
        "the last document starts hidden behind the arrows"
    );
    let button = h.ui()[host]
        .active_files_rect()
        .expect("the dropdown button");
    let point = tab_absolute(
        &h,
        Point::new(button.x + button.width / 2, button.y + button.height / 2),
    );
    h.click(point);
    assert_eq!(
        h.ui().popup_count(),
        1,
        "the Active Files list is an ordinary popup menu"
    );
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui().popup_count(), 0);
    assert_eq!(h.ui()[host].active_document_id(), Some("doc8"));
    assert!(
        h.ui()[host].tab_rect("doc8").is_some(),
        "choosing the document scrolls its tab into view"
    );
    assert!(
        h.app().log.contains(&TabMsg::Activate("doc8".to_owned())),
        "the activation is a user action"
    );
}

#[test]
fn ctrl_tab_sequence_ends_when_ctrl_is_released() {
    let mut h = tab_harness();
    let host = h.app().host;
    let docs = h.app().docs.clone();
    h.ui().activate_panel(docs[1]);
    h.ui().activate_panel(docs[2]);
    h.ui().focus(host);
    h.key_down(Key::Control, Modifiers::CTRL);
    h.press_key(Key::Tab, Modifiers::CTRL);
    assert_eq!(
        h.ui()[host].active_document_id(),
        Some("doc1"),
        "Ctrl+Tab picks the previous document"
    );
    h.key_up(Key::Control, Modifiers::NONE);
    h.press_key(Key::Tab, Modifiers::CTRL);
    assert_eq!(
        h.ui()[host].active_document_id(),
        Some("doc2"),
        "after Ctrl is released, Ctrl+Tab returns to the previous document again"
    );
}

#[test]
fn ctrl_tab_walks_the_most_recently_used_order() {
    let mut h = tab_harness();
    let host = h.app().host;
    let docs = h.app().docs.clone();
    h.ui().activate_panel(docs[1]);
    h.ui().activate_panel(docs[2]);
    h.ui().focus(host);
    h.press_key(Key::Tab, Modifiers::CTRL);
    assert_eq!(
        h.ui()[host].active_document_id(),
        Some("doc1"),
        "Ctrl+Tab picks the previous document, not the next tab"
    );
    h.press_key(
        Key::Tab,
        Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(
        h.ui()[host].active_document_id(),
        Some("doc2"),
        "Ctrl+Shift+Tab goes back the other way"
    );
}

#[test]
fn closing_a_document_activates_mru_then_neighbour_never_first_tab() {
    // A fresh strip has no activation history: closing the first tab picks the right neighbour.
    let mut first = tab_harness();
    let first_host = first.app().host;
    let first_docs = first.app().docs.clone();
    first.ui().remove_panel(first_docs[0]);
    assert_eq!(first.ui()[first_host].active_document_id(), Some("doc1"));

    // With only the closed document ever activated there is still no remaining MRU
    // history, so closing a middle tab picks its left neighbour.
    let mut middle = tab_harness();
    let middle_host = middle.app().host;
    let middle_docs = middle.app().docs.clone();
    middle.ui().activate_panel(middle_docs[4]);
    middle.ui().remove_panel(middle_docs[4]);
    assert_eq!(
        middle.ui()[middle_host].active_document_id(),
        Some("doc3"),
        "no remaining MRU history falls back to the tab to the left"
    );

    let mut h = tab_harness();
    let host = h.app().host;
    let docs = h.app().docs.clone();
    // Build MRU history: doc1, then doc4, then doc5 is active.
    h.ui().activate_panel(docs[1]);
    h.ui().activate_panel(docs[4]);
    h.ui().activate_panel(docs[5]);
    h.ui().remove_panel(docs[5]);
    assert_eq!(
        h.ui()[host].active_document_id(),
        Some("doc4"),
        "the most recently used remaining document wins over the left neighbour"
    );
    // Closing a non-active tab leaves the active document alone.
    h.ui().remove_panel(docs[1]);
    assert_eq!(h.ui()[host].active_document_id(), Some("doc4"));
    h.ui().remove_panel(docs[2]);
    assert_eq!(h.ui()[host].active_document_id(), Some("doc4"));
    // The earlier MRU documents have since closed, so nothing is left in the
    // history and the active tab falls back to its left neighbour.
    h.ui().remove_panel(docs[4]);
    assert_eq!(
        h.ui()[host].active_document_id(),
        Some("doc3"),
        "closing the active tab with no remaining MRU history picks its left neighbour"
    );

    // Ctrl+Tab uses the same MRU order and records the visited document.
    h.ui().activate_panel(docs[6]);
    h.ui().activate_panel(docs[7]);
    h.ui().activate_panel(docs[8]);
    let order = h.ui()[host].document_mru_order();
    assert_eq!(order[..3], ["doc8", "doc7", "doc6"]);
    h.ui().focus(host);
    h.press_key(Key::Tab, Modifiers::CTRL);
    assert_eq!(h.ui()[host].active_document_id(), Some("doc7"));
    h.ui().remove_panel(docs[7]);
    assert_eq!(
        h.ui()[host].active_document_id(),
        Some("doc8"),
        "closing a document reached with Ctrl+Tab returns to the previous MRU document"
    );
}

#[test]
fn ctrl_f4_closes_the_active_document() {
    let mut h = tab_harness();
    let host = h.app().host;
    let docs = h.app().docs.clone();
    h.ui().activate_panel(docs[3]);
    h.ui().focus(host);
    h.press_key(Key::F(4), command_modifiers());
    assert_eq!(h.ui()[host].is_panel_closed("doc3"), Some(true));
    assert!(h.app().log.contains(&TabMsg::Close("doc3".to_owned())));
}

#[test]
fn a_middle_click_closes_a_tab_only_when_enabled() {
    let mut h = tab_harness();
    h.render();
    let host = h.app().host;
    let tab = h.ui()[host].tab_rect("doc1").expect("the second tab");
    let point = tab_absolute(
        &h,
        Point::new(tab.x + tab.width / 2, tab.y + tab.height / 2),
    );
    h.pointer_move(point);
    h.mouse_button(MouseButton::Middle, true);
    h.mouse_button(MouseButton::Middle, false);
    assert_eq!(h.ui()[host].is_panel_closed("doc1"), Some(true));

    // The default host leaves the middle button alone.
    let mut classic = harness();
    classic.render();
    let dock = classic.app().host;
    let cpp = classic.ui()[dock].tab_rect("cpp").expect("the cpp tab");
    let point = absolute(
        &classic,
        Point::new(cpp.x + cpp.width / 2, cpp.y + cpp.height / 2),
    );
    classic.pointer_move(point);
    classic.mouse_button(MouseButton::Middle, true);
    classic.mouse_button(MouseButton::Middle, false);
    assert_eq!(classic.ui()[dock].is_panel_closed("cpp"), Some(false));
}

#[test]
fn a_per_tab_close_glyph_closes_that_document() {
    let mut h = tab_harness();
    h.render();
    let host = h.app().host;
    // The glyph sits at the tab's right end; the click must not first activate it.
    let glyph = h.ui()[host]
        .tab_close_rect("doc2")
        .expect("a per-tab close glyph");
    let point = tab_absolute(
        &h,
        Point::new(glyph.x + glyph.width / 2, glyph.y + glyph.height / 2),
    );
    h.click(point);
    assert_eq!(h.ui()[host].is_panel_closed("doc2"), Some(true));
    assert!(h.app().log.contains(&TabMsg::Close("doc2".to_owned())));
}

struct FixedTabApp {
    host: Handle<DockHost<TabMsg>>,
}

impl Application for FixedTabApp {
    type Message = TabMsg;

    fn init(ui: &mut Ui<TabMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Fixed tabs")
            .position(4, 4)
            .size(620, 440);
        let host = form.add(
            DockHost::new()
                .tab_close_buttons(true)
                .middle_click_closes(true)
                .on_close(|id| TabMsg::Close(id.to_owned())),
        );
        form.ui().dock_document(
            host,
            DockPanel::new("Welcome").id("fixed").closable(false),
            panel_content("Welcome"),
        );
        form.ui().dock_document(
            host,
            DockPanel::new("Document").id("closable"),
            panel_content("Document"),
        );
        Self { host }
    }

    fn update(&mut self, _message: TabMsg, _ui: &mut Ui<TabMsg>) {}
}

#[test]
fn non_closable_document_tab_has_no_per_tab_close_glyph() {
    let mut h = Harness::<FixedTabApp>::new(640, 460).expect("a GPU adapter");
    h.render();
    let host = h.app().host;
    assert_eq!(
        h.ui()[host].tab_close_rect("fixed"),
        None,
        "non-closable tab has no close glyph"
    );
    let fixed = h.ui()[host].tab_rect("fixed").expect("fixed tab");
    let closable = h.ui()[host].tab_rect("closable").expect("closable tab");
    assert!(
        fixed.width < closable.width,
        "non-closable tab reserves no close-glyph space: {fixed:?} vs {closable:?}"
    );
    // Middle click does not close it either, while the closable tab still closes.
    let host_rect = h.widget_rect(host).expect("host laid out");
    let point = Point::new(
        host_rect.x + fixed.x + fixed.width / 2,
        host_rect.y + fixed.y + fixed.height / 2,
    );
    h.pointer_move(point);
    h.mouse_button(MouseButton::Middle, true);
    h.mouse_button(MouseButton::Middle, false);
    assert_eq!(h.ui()[host].is_panel_closed("fixed"), Some(false));
    let glyph = h.ui()[host]
        .tab_close_rect("closable")
        .expect("closable tab glyph");
    let point = Point::new(
        host_rect.x + glyph.x + glyph.width / 2,
        host_rect.y + glyph.y + glyph.height / 2,
    );
    h.click(point);
    assert_eq!(h.ui()[host].is_panel_closed("closable"), Some(true));
}

#[test]
fn removing_panels_after_a_restored_layout_with_documents_keeps_the_host_consistent() {
    let mut h = tab_harness();
    h.render();
    let host = h.app().host;
    let layout = h.ui()[host].layout();
    h.ui().apply_dock_layout(host, &layout);
    h.render();
    let doc = h.app().docs[0];
    h.ui().remove_panel(doc);
    h.render();
    assert_eq!(h.ui()[host].panel_caption("doc0"), None);
    assert!(h.ui()[host].active_document_id().is_some());
}

#[test]
fn titles_update_in_host_tabs_captions_auto_hide_and_floating_windows() {
    let mut h = harness();
    let (host, inspector, project, help, cpp) = (
        h.app().host,
        h.app().inspector,
        h.app().project,
        h.app().help,
        h.app().cpp,
    );
    h.ui().set_panel_caption(inspector, "Inspector 2");
    assert_eq!(h.ui()[inspector].caption(), "Inspector 2");
    assert_eq!(h.ui()[host].panel_caption("inspector"), Some("Inspector 2"));

    // The DockPanel setter also reaches the host on the next UI sync (tabbed group).
    h.ui()[project].set_caption("Projects 2");
    h.render();
    assert_eq!(h.ui()[host].panel_caption("project"), Some("Projects 2"));

    // A document tab's caption follows its panel title too.
    h.ui().set_dirty(cpp, true);
    h.ui()[cpp].set_caption("Unit9.cpp");
    h.render();
    assert_eq!(
        h.ui()[host].document_caption("cpp").as_deref(),
        Some("Unit9.cpp")
    );

    // A floating tool window's caption follows both setters.
    h.ui().float(inspector, Rect::new(120, 60, 240, 260));
    h.render();
    let form = h.ui().floating_form(inspector).expect("a tool window");
    assert_eq!(
        h.ui().form_caption(form),
        Some("Inspector 2"),
        "floating a pane uses its current title"
    );
    h.ui().set_panel_caption(inspector, "Properties");
    assert_eq!(h.ui().form_caption(form), Some("Properties"));
    h.ui()[inspector].set_caption("Properties 2");
    h.render();
    assert_eq!(h.ui().form_caption(form), Some("Properties 2"));
    assert_eq!(
        h.ui()[host].panel_caption("inspector"),
        Some("Properties 2")
    );
    h.ui().redock(inspector);
    h.render();

    // Auto-hide edge tabs read the same host title.
    let pin = h.ui()[host].pin_rect("help").expect("help has a pin");
    h.click(absolute(&h, pin.origin()) + Point::new(pin.width / 2, pin.height / 2));
    assert_eq!(
        h.ui()[host].panel_state("help"),
        Some(DockPanelState::AutoHidden)
    );
    h.ui().set_panel_caption(help, "Help 2");
    assert_eq!(h.ui()[host].panel_caption("help"), Some("Help 2"));
    h.ui()[help].set_caption("Help 3");
    h.render();
    assert_eq!(h.ui()[host].panel_caption("help"), Some("Help 3"));
}

#[derive(Debug, Clone, PartialEq)]
enum CleanupMsg {
    CloseRequested(String),
}

struct CleanupApp {
    host: Handle<DockHost<CleanupMsg>>,
    log: Vec<CleanupMsg>,
}

impl Application for CleanupApp {
    type Message = CleanupMsg;

    fn init(ui: &mut Ui<CleanupMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Cleanup").position(4, 4).size(640, 440);
        let host = form.add(
            DockHost::new().on_close_requested(|id| CleanupMsg::CloseRequested(id.to_owned())),
        );
        Self {
            host,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: CleanupMsg, _ui: &mut Ui<CleanupMsg>) {
        self.log.push(message);
    }
}

#[test]
fn removing_100_documents_frees_their_widget_subtrees() {
    let mut h = Harness::<CleanupApp>::new(660, 480).expect("a GPU adapter");
    let host = h.app().host;
    let panels_before = h.widgets::<DockPanel>().len();
    let memos_before = h.widgets::<Memo<CleanupMsg>>().len();
    let mut docs = Vec::new();
    for index in 0..100 {
        let id = format!("doc{index}");
        let (panel, memo) = h.ui().dock_document(
            host,
            DockPanel::new(format!("Document {index}")).id(id),
            Memo::new("contents"),
        );
        docs.push((panel, memo));
    }
    h.render();
    assert_eq!(h.widgets::<DockPanel>().len(), panels_before + 100);
    assert_eq!(h.widgets::<Memo<CleanupMsg>>().len(), memos_before + 100);

    for (panel, memo) in &docs {
        assert!(h.ui().remove_panel(*panel));
        assert!(h.ui().get(*panel).is_none(), "the panel handle is stale");
        assert!(h.ui().get(*memo).is_none(), "the content handle is stale");
    }
    h.render();
    assert_eq!(h.widgets::<DockPanel>().len(), panels_before);
    assert_eq!(h.widgets::<Memo<CleanupMsg>>().len(), memos_before);
    assert!(
        h.ui()
            .dock_layout(host)
            .expect("the host")
            .panels
            .is_empty()
    );
    assert!(h.ui()[host].document_order().is_empty());
    assert!(!h.ui().remove_panel(docs[0].0), "removing twice is a no-op");
}

#[test]
fn a_close_request_waits_for_the_app_and_remove_panel_destroys_the_tab() {
    let mut h = Harness::<CleanupApp>::new(660, 480).expect("a GPU adapter");
    let host = h.app().host;
    let panels_before = h.widgets::<DockPanel>().len();
    let (panel, memo) = h.ui().dock_document(
        host,
        DockPanel::new("Unsaved").id("doc0"),
        Memo::new("dirty text"),
    );
    h.ui().activate_panel(panel);
    h.render();
    let close = h.ui()[host]
        .document_close_rect()
        .expect("a document close button");
    let host_rect = h.widget_rect(host).expect("the host");
    h.click(host_rect.origin() + close.origin() + Point::new(close.width / 2, close.height / 2));

    assert_eq!(h.app().log, [CleanupMsg::CloseRequested("doc0".to_owned())]);
    assert_eq!(h.ui()[host].is_panel_closed("doc0"), Some(false));
    assert!(
        h.ui().get(panel).is_some(),
        "the panel stays open until answered"
    );
    assert!(h.widget_rect(panel).is_some());

    // Ignoring the request keeps the tab; answering with remove_panel destroys it.
    h.render();
    assert!(h.ui().get(panel).is_some());
    assert!(h.ui().remove_panel(panel));
    h.render();
    assert!(h.ui().get(panel).is_none());
    assert!(h.ui().get(memo).is_none());
    assert_eq!(h.ui()[host].panel_caption("doc0"), None);
    assert_eq!(h.widgets::<DockPanel>().len(), panels_before);
}

#[test]
fn removing_a_floating_panel_closes_its_tool_window_and_leaves_no_layout_entry() {
    let mut h = Harness::<CleanupApp>::new(660, 480).expect("a GPU adapter");
    let host = h.app().host;
    let panels_before = h.widgets::<DockPanel>().len();
    let (panel, memo) = h.ui().dock_tool(
        host,
        DockPanel::new("Tool").id("tool"),
        DockSide::Left,
        Memo::new("contents"),
    );
    h.ui().float(panel, Rect::new(120, 60, 240, 220));
    h.render();
    let form = h.ui().floating_form(panel).expect("a tool window");
    assert!(h.form_rect(form).is_some());
    assert!(h.ui().remove_panel(panel));
    h.render();
    assert!(h.ui().floating_form(panel).is_none());
    assert!(h.form_rect(form).is_none(), "the tool window closed");
    assert!(h.ui().get(memo).is_none());
    assert_eq!(h.widgets::<DockPanel>().len(), panels_before);
    assert!(h.ui()[host].panel_caption("tool").is_none());
    h.ui().reset_dock_layout(host);
    assert!(h.ui()[host].panel_caption("tool").is_none());
}

#[test]
fn removing_a_panel_closes_its_popup_and_releases_focus() {
    let mut h = Harness::<CleanupApp>::new(660, 480).expect("a GPU adapter");
    let host = h.app().host;
    let (panel, combo) = h.ui().dock_document(
        host,
        DockPanel::new("Picker").id("doc0"),
        ComboBox::new()
            .style(ComboStyle::DropDownList)
            .items(["One", "Two", "Three"]),
    );
    h.render();
    h.focus_widget(combo);
    h.click_widget(combo);
    assert!(h.ui().has_popup(), "the drop-down is open");
    assert!(h.has_focus(combo));

    assert!(h.ui().remove_panel(panel));
    h.render();
    assert!(!h.ui().has_popup(), "the destroyed widget's popup closed");
    assert!(!h.has_focus(combo));
    assert!(h.ui().get(combo).is_none());
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn the_document_strip_with_a_dirty_tab_and_open_list_renders_in_every_theme() {
    let mut h = tab_harness();
    let host = h.app().host;
    let doc = h.app().docs[0];
    h.ui().set_dirty(doc, true);
    h.render();
    let button = h.ui()[host]
        .active_files_rect()
        .expect("the dropdown button");
    let point = tab_absolute(
        &h,
        Point::new(button.x + button.width / 2, button.y + button.height / 2),
    );
    h.click(point);
    assert_eq!(h.ui().popup_count(), 1);
    h.assert_snapshot("dock_docs_menu_classic");
    h.ui()
        .set_theme(bevel::Theme::try_xp().expect("XP is embedded"));
    h.assert_snapshot("dock_docs_menu_xp");
    h.ui()
        .set_theme(bevel::Theme::try_vista().expect("Vista is embedded"));
    h.assert_snapshot("dock_docs_menu_vista");
}

// --- Activation makes the panel visible before on_activate --------------------------------

#[derive(Debug, Clone, PartialEq)]
enum FocusMsg {
    Activate(String),
    Other,
}

struct FocusDock {
    host: Handle<DockHost<FocusMsg>>,
    cpp_edit: Handle<Edit<FocusMsg>>,
    header_edit: Handle<Edit<FocusMsg>>,
    activation_focus: Vec<(String, bool)>,
}

impl Application for FocusDock {
    type Message = FocusMsg;

    fn init(ui: &mut Ui<FocusMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Focus dock")
            .position(4, 4)
            .size(620, 440);
        let host = form.add(
            DockHost::new()
                .on_activate(|id| FocusMsg::Activate(id.to_owned()))
                .on_layout_changed(FocusMsg::Other),
        );
        let (_, cpp_edit) = form.ui().dock_document(
            host,
            DockPanel::new("Unit1.cpp").id("cpp"),
            Edit::new("cpp"),
        );
        let (_, header_edit) = form.ui().dock_document(
            host,
            DockPanel::new("Unit1.h").id("header"),
            Edit::new("header"),
        );
        Self {
            host,
            cpp_edit,
            header_edit,
            activation_focus: Vec::new(),
        }
    }

    fn update(&mut self, message: FocusMsg, ui: &mut Ui<FocusMsg>) {
        if let FocusMsg::Activate(id) = message {
            let target = if id == "header" {
                self.header_edit
            } else {
                self.cpp_edit
            };
            ui.focus(target);
            self.activation_focus.push((id, ui.has_focus(target)));
        }
    }
}

#[test]
fn dock_activation_shows_the_new_document_before_on_activate() {
    let mut h = Harness::<FocusDock>::new(640, 460).expect("a GPU adapter");
    let (host, cpp_edit, header_edit) = (h.app().host, h.app().cpp_edit, h.app().header_edit);
    h.ui().focus(host);
    h.press_key(Key::Tab, Modifiers::CTRL);
    assert_eq!(
        h.app().activation_focus.last(),
        Some(&("header".to_owned(), true)),
        "the app can focus a widget in the newly active document"
    );
    assert!(h.has_focus(header_edit));

    // A document tab click follows the same order: layout, then the activation message.
    h.render();
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    let tab = h.ui()[host].tab_rect("cpp").expect("the cpp tab");
    let point = host_rect.origin() + tab.origin() + Point::new(tab.width / 2, tab.height / 2);
    h.click(point);
    assert_eq!(
        h.app().activation_focus.last(),
        Some(&("cpp".to_owned(), true)),
        "clicking a tab activates it before reporting"
    );
    assert!(h.has_focus(cpp_edit));
}

// ==== Auto-hide flyout paint order over pinned panes and document edges =====================

struct FlyoutPanesApp {
    host: Handle<DockHost<()>>,
    left: Handle<DockPanel>,
    right: Handle<DockPanel>,
    top: Handle<DockPanel>,
    bottom: Handle<DockPanel>,
}

const FLYOUT_PANES_WIDTH: i32 = 720;
const FLYOUT_PANES_HEIGHT: i32 = 520;
const FLYOUT_PANES_SIDES: [DockSide; 4] = [
    DockSide::Left,
    DockSide::Right,
    DockSide::Top,
    DockSide::Bottom,
];

fn flyout_side_id(side: DockSide) -> &'static str {
    match side {
        DockSide::Left => "left",
        DockSide::Right => "right",
        DockSide::Top => "top",
        DockSide::Bottom => "bottom",
        _ => unreachable!("only tool sides have flyouts"),
    }
}

impl FlyoutPanesApp {
    fn panel(&self, side: DockSide) -> Handle<DockPanel> {
        match side {
            DockSide::Left => self.left,
            DockSide::Right => self.right,
            DockSide::Top => self.top,
            DockSide::Bottom => self.bottom,
            _ => unreachable!("only tool sides have flyouts"),
        }
    }
}

impl Application for FlyoutPanesApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Flyout Panes")
            .position(4, 4)
            .size(FLYOUT_PANES_WIDTH, FLYOUT_PANES_HEIGHT);
        let host = form.add(DockHost::new().sizes(DockSizes {
            left: 130,
            right: 130,
            top: 100,
            bottom: 100,
        }));
        let (left, _) = form.ui().dock_tool(
            host,
            DockPanel::new("Left").id("left"),
            DockSide::Left,
            panel_content("Left"),
        );
        let (right, _) = form.ui().dock_tool(
            host,
            DockPanel::new("Right").id("right"),
            DockSide::Right,
            panel_content("Right"),
        );
        let (top, _) = form.ui().dock_tool(
            host,
            DockPanel::new("Top").id("top"),
            DockSide::Top,
            panel_content("Top"),
        );
        let (bottom, _) = form.ui().dock_tool(
            host,
            DockPanel::new("Bottom").id("bottom"),
            DockSide::Bottom,
            panel_content("Bottom"),
        );
        let _ = form.ui().dock_document(
            host,
            DockPanel::new("Doc A").id("doc_a"),
            panel_content("Doc A"),
        );
        let _ = form.ui().dock_document(
            host,
            DockPanel::new("Doc B").id("doc_b"),
            panel_content("Doc B"),
        );
        Self {
            host,
            left,
            right,
            top,
            bottom,
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn flyout_panes_harness(scale: u32) -> Harness<FlyoutPanesApp> {
    if scale == 1 {
        Harness::<FlyoutPanesApp>::new(760, 560).expect("a GPU adapter")
    } else {
        Harness::<FlyoutPanesApp>::with_scale(760, 560, scale).expect("a GPU adapter")
    }
}

fn apply_flyout_theme(h: &mut Harness<FlyoutPanesApp>, name: &str) {
    let theme = match name {
        "classic" => bevel::Theme::classic(),
        #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
        "xp" => bevel::Theme::try_xp().expect("XP is embedded"),
        #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
        "vista" => bevel::Theme::try_vista().expect("Vista is embedded"),
        _ => unreachable!("unknown theme"),
    };
    h.ui().set_theme(theme);
}

fn reset_flyout_panes(h: &mut Harness<FlyoutPanesApp>) {
    let host = h.app().host;
    let form = h.ui().form_of(host).expect("the host has a form");
    h.ui()
        .set_form_bounds(form, 0, 0, FLYOUT_PANES_WIDTH, FLYOUT_PANES_HEIGHT);
    for side in FLYOUT_PANES_SIDES {
        let id = flyout_side_id(side);
        let panel = h.app().panel(side);
        if h.ui()[host].panel_state(id) == Some(DockPanelState::AutoHidden) {
            assert!(h.ui().set_panel_auto_hidden(panel, false));
        }
        if h.ui()[host].is_panel_closed(id) == Some(true) {
            h.ui().show_panel(panel);
        }
    }
    h.paint();
}

/// Opens `side`'s auto-hide flyout through a real hover over its edge tab and returns the
/// frame plus the flyout rectangle in desktop logical pixels.
fn hover_flyout(h: &mut Harness<FlyoutPanesApp>, side: DockSide) -> (Screenshot, Rect) {
    let host = h.app().host;
    let id = flyout_side_id(side);
    let panel = h.app().panel(side);
    if h.ui()[host].panel_state(id) != Some(DockPanelState::AutoHidden) {
        assert!(h.ui().set_panel_auto_hidden(panel, true));
    }
    h.paint();
    let host_rect = h.widget_rect(host).expect("the host is laid out");
    let tab = h.ui()[host]
        .auto_hide_rect(id)
        .unwrap_or_else(|| panic!("{id} has an auto-hide tab"));
    h.pointer_move(Point::new(1, 1));
    h.pointer_move(host_rect.origin() + Point::new(tab.x + tab.width / 2, tab.y + tab.height / 2));
    h.run_timers();
    assert!(
        h.ui()[host].is_flyout_open(id),
        "{id}'s flyout opens on hovering its tab"
    );
    let image = h.render();
    let rect = h.ui()[host]
        .flyout_rect()
        .expect("the flyout has a rectangle")
        .translate(host_rect.origin());
    (image, rect)
}

#[test]
fn pinned_panes_do_not_draw_over_an_open_flyout() {
    #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
    let themes: &[&str] = &["classic", "xp", "vista"];
    #[cfg(not(all(feature = "theme-xp", feature = "theme-vista")))]
    let themes: &[&str] = &["classic"];
    for scale in [1u32, 2] {
        let mut h = flyout_panes_harness(scale);
        for &theme in themes {
            apply_flyout_theme(&mut h, theme);
            h.render();
            for side in FLYOUT_PANES_SIDES {
                reset_flyout_panes(&mut h);
                let (docked_image, docked_rect) = hover_flyout(&mut h, side);
                let host = h.app().host;
                let host_rect = h.widget_rect(host).expect("the host is laid out");

                // Close every other side's pane, keeping the document area and the target
                // pane's auto-hide strip. The flyout itself must look exactly the same.
                for other in FLYOUT_PANES_SIDES {
                    if other == side {
                        continue;
                    }
                    let id = flyout_side_id(other);
                    if h.ui()[host].is_panel_closed(id) != Some(true) {
                        let panel = h.app().panel(other);
                        h.ui().close_panel(panel);
                    }
                }
                let target = h.app().panel(side);
                assert!(h.ui().set_panel_auto_hidden(target, false));
                assert!(h.ui().set_panel_auto_hidden(target, true));
                if matches!(side, DockSide::Top | DockSide::Bottom) {
                    // A top/bottom flyout spans the centre between the left and right zones.
                    // Give the pane-less host the same centre width so both flyouts have the
                    // same rectangle size and content, and compare them relative to their
                    // origins.
                    let form = h.ui().form_of(host).expect("the host has a form");
                    let width = FLYOUT_PANES_WIDTH - host_rect.width + docked_rect.width;
                    h.ui()
                        .set_form_bounds(form, 0, 0, width, FLYOUT_PANES_HEIGHT);
                    h.paint();
                }
                let (plain_image, plain_rect) = hover_flyout(&mut h, side);

                assert_eq!(
                    docked_rect.size(),
                    plain_rect.size(),
                    "{theme} {side:?} at {scale}x: the flyout keeps its size with and without the other panes"
                );
                let s = scale as i32;
                let width = docked_rect.width * s;
                let height = docked_rect.height * s;
                let mut differing = 0usize;
                let mut first = None;
                for y in 0..height {
                    for x in 0..width {
                        let a = docked_image.pixel(
                            (docked_rect.x * s + x) as u32,
                            (docked_rect.y * s + y) as u32,
                        );
                        let b = plain_image
                            .pixel((plain_rect.x * s + x) as u32, (plain_rect.y * s + y) as u32);
                        if a.iter().zip(b.iter()).any(|(a, b)| a.abs_diff(*b) > 2) {
                            differing += 1;
                            if first.is_none() {
                                first = Some((x, y, a, b));
                            }
                        }
                    }
                }
                assert_eq!(
                    differing, 0,
                    "{theme} {side:?} at {scale}x: {differing} pixels inside the flyout changed by more than 2 per channel when the other panes were removed (first {first:?})"
                );
            }
        }
    }
}

// ==== Auto-hide flyout hover across children, popups and focus ===============================

struct FlyoutApp {
    form: FormId,
    host: Handle<DockHost<()>>,
    _panel: Handle<DockPanel>,
    edit: Handle<Edit<()>>,
    combo: Handle<ComboBox<()>>,
    child_label: Handle<Label>,
    outside_label: Handle<Label>,
}

impl Application for FlyoutApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Flyout").position(4, 4).size(620, 440);
        let form_id = form.id();
        let host = form.add(DockHost::new());
        let (panel, content) = form.ui().dock_tool(
            host,
            DockPanel::new("Inspector").id("inspector"),
            DockSide::Left,
            Panel::new()
                .bevel_outer(Bevel::None)
                .with_caption("Inspector")
                .align(bevel::Align::Client),
        );
        let edit = form.add_to(content, Edit::new("focus me").bounds(8, 30, 150, 21));
        let combo = form.add_to(
            content,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["One", "Two", "Three", "Four", "Five", "Six"])
                .with_selected(0)
                .bounds(8, 60, 150, 21),
        );
        let child_label = form.add_to(content, Label::new("Child").bounds(8, 90, 150, 13));
        let (_, doc_content) = form.ui().dock_document(
            host,
            DockPanel::new("Document").id("doc"),
            Panel::new()
                .bevel_outer(Bevel::None)
                .align(bevel::Align::Client),
        );
        let outside_label = form.add_to(doc_content, Label::new("Outside").bounds(350, 8, 120, 13));
        Self {
            form: form_id,
            host,
            _panel: panel,
            edit,
            combo,
            child_label,
            outside_label,
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn flyout_harness() -> Harness<FlyoutApp> {
    let mut h = Harness::<FlyoutApp>::new(640, 460).expect("a GPU adapter");
    h.render();
    h
}

fn flyout_abs(h: &Harness<FlyoutApp>, host_point: Point) -> Point {
    h.widget_rect(h.app().host).expect("host laid out").origin() + host_point
}

fn open_inspector_flyout(h: &mut Harness<FlyoutApp>) {
    let host = h.app().host;
    if h.ui()[host].panel_state("inspector") != Some(DockPanelState::AutoHidden) {
        let pin = h.ui()[host]
            .pin_rect("inspector")
            .expect("the inspector has a pin");
        h.click(flyout_abs(h, pin.origin()) + Point::new(pin.width / 2, pin.height / 2));
    }
    let tab = h.ui()[host]
        .auto_hide_rect("inspector")
        .expect("the inspector has an auto-hide tab");
    h.pointer_move(flyout_abs(h, tab.origin()) + Point::new(tab.width / 2, tab.height / 2));
    h.run_timers();
    assert!(h.ui()[host].is_flyout_open("inspector"));
}

fn widget_center<W: bevel::Widget<()>>(h: &Harness<FlyoutApp>, widget: Handle<W>) -> Point {
    let rect = h.widget_rect(widget).expect("widget laid out");
    Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2)
}

#[test]
fn flyout_stays_open_over_child_widgets_and_closes_after_leaving() {
    let mut h = flyout_harness();
    let host = h.app().host;
    let (edit, combo, child_label) = (h.app().edit, h.app().combo, h.app().child_label);
    open_inspector_flyout(&mut h);

    // The child widgets are inside the flyout's content, not the caption.
    for point in [
        widget_center(&h, child_label),
        widget_center(&h, combo),
        widget_center(&h, edit),
    ] {
        h.pointer_move(point);
        h.run_timers_after(std::time::Duration::from_millis(500));
        assert!(
            h.ui()[host].is_flyout_open("inspector"),
            "the flyout stays open while the pointer is over a child widget"
        );
    }

    // Leaving both the flyout and its tab starts the 300 ms hide delay.
    h.pointer_move(flyout_abs(&h, Point::new(560, 200)));
    assert!(
        h.ui()[host].is_flyout_open("inspector"),
        "still open before the hide delay"
    );
    h.run_timers_after(std::time::Duration::from_millis(100));
    assert!(
        h.ui()[host].is_flyout_open("inspector"),
        "still open inside the hide delay"
    );
    h.run_timers_after(std::time::Duration::from_millis(400));
    assert!(
        !h.ui()[host].is_flyout_open("inspector"),
        "closed after the pointer left the flyout and its tab"
    );
}

#[test]
fn flyout_stays_open_over_a_dropdown_opened_from_it() {
    let mut h = flyout_harness();
    let host = h.app().host;
    let combo = h.app().combo;
    open_inspector_flyout(&mut h);

    let rect = h.widget_rect(combo).expect("combo laid out");
    h.click(Point::new(rect.x + 20, rect.y + 10));
    assert!(
        h.ui()[combo].is_dropped_down(),
        "the combo dropdown is open"
    );

    let popup = h.ui().popup_rect(0).expect("a popup rectangle");
    let client = h.form_client_rect(h.app().form).expect("form client");
    let in_popup = client.origin() + popup.origin() + Point::new(20, 20);
    h.pointer_move(in_popup);
    h.run_timers_after(std::time::Duration::from_millis(500));
    assert!(
        h.ui()[host].is_flyout_open("inspector"),
        "moving over the dropdown keeps the flyout open"
    );

    // Escape closes the dropdown; moving outside then closes the flyout after its delay.
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[combo].is_dropped_down());
    h.pointer_move(flyout_abs(&h, Point::new(560, 200)));
    h.run_timers();
    assert!(!h.ui()[host].is_flyout_open("inspector"));
}

#[test]
fn flyout_stays_open_over_a_menu_opened_from_it() {
    let mut h = flyout_harness();
    let host = h.app().host;
    open_inspector_flyout(&mut h);

    // Open a context menu anchored inside the open flyout (form client coordinates).
    let host_rect = h.widget_rect(host).expect("host laid out");
    let client = h.form_client_rect(h.app().form).expect("form client");
    let host_in_form = host_rect.origin() - client.origin();
    let anchor = host_in_form + Point::new(40, 80);
    let menu = Menu::new()
        .item(MenuItem::new("First"))
        .item(MenuItem::new("Second"));
    let form = h.app().form;
    h.ui().popup_menu(form, menu, anchor);
    let popup = h.ui().popup_rect(0).expect("the menu popup");
    let point = host_in_form + popup.origin() + Point::new(20, 12);
    h.pointer_move(point);
    h.run_timers_after(std::time::Duration::from_millis(500));
    assert!(
        h.ui()[host].is_flyout_open("inspector"),
        "moving over the menu keeps the flyout open"
    );
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.ui().popup_count(), 0, "the menu closed");
}

#[test]
fn clicking_outside_closes_the_flyout_at_once() {
    let mut h = flyout_harness();
    let host = h.app().host;
    let outside = h.app().outside_label;
    open_inspector_flyout(&mut h);

    let point = widget_center(&h, outside);
    h.pointer_move(point);
    assert!(
        h.ui()[host].is_flyout_open("inspector"),
        "moving outside alone only starts the delay"
    );
    h.run_timers_after(std::time::Duration::from_millis(50));
    assert!(h.ui()[host].is_flyout_open("inspector"));
    // Reopen for the click case.
    h.pointer_move(flyout_abs(&h, Point::new(100, 40)));
    h.run_timers_after(std::time::Duration::from_millis(500));
    if !h.ui()[host].is_flyout_open("inspector") {
        open_inspector_flyout(&mut h);
    }
    h.click(widget_center(&h, outside));
    assert!(
        !h.ui()[host].is_flyout_open("inspector"),
        "a click outside closes the flyout without waiting for the hover delay"
    );
}

#[test]
fn keyboard_focus_inside_keeps_the_flyout_open_and_focus_leaving_closes_it() {
    let mut h = flyout_harness();
    let host = h.app().host;
    let edit = h.app().edit;
    open_inspector_flyout(&mut h);

    h.focus_widget(edit);
    assert!(h.has_focus(edit));
    // The pointer leaves the window; the focused child still keeps the flyout open.
    h.pointer_leave();
    h.run_timers_after(std::time::Duration::from_millis(500));
    assert!(
        h.ui()[host].is_flyout_open("inspector"),
        "keyboard focus inside holds the flyout open"
    );

    // Moving focus out to the host closes it immediately (focus leaving).
    h.focus_widget(host);
    assert!(
        !h.ui()[host].is_flyout_open("inspector"),
        "focus leaving the flyout closes it"
    );

    // Esc closes an open flyout even with focus inside a child widget.
    open_inspector_flyout(&mut h);
    h.focus_widget(edit);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(
        !h.ui()[host].is_flyout_open("inspector"),
        "Esc reaches the dock host from a focused child"
    );
}

#[test]
fn preview_tabs_set_paint_and_double_click_promotes() {
    let mut h = harness();
    let host = h.app().host;
    let cpp = h.app().cpp;
    assert!(!h.ui()[cpp].is_preview());
    assert_eq!(h.ui()[host].is_panel_preview("cpp"), Some(false));

    // Runtime setter: widget and host both know, title stays in sync, pixels change.
    let before = h.render();
    h.ui().set_panel_preview(cpp, true);
    assert!(h.ui()[cpp].is_preview());
    assert_eq!(h.ui()[host].is_panel_preview("cpp"), Some(true));
    let preview = h.render();
    assert_ne!(
        before.pixels, preview.pixels,
        "the preview tab title is painted in synthetic italics"
    );
    h.ui()[cpp].set_caption("Unit9.cpp");
    h.render();
    assert!(
        h.ui()[cpp].is_preview(),
        "renaming a preview tab keeps the preview flag"
    );
    assert_eq!(
        h.ui()[host].document_caption("cpp").as_deref(),
        Some("Unit9.cpp")
    );

    // Double-clicking the tab title reports the panel id; a single click does not.
    let tab = h.ui()[host].tab_rect("cpp").expect("cpp tab");
    let point = absolute(
        &h,
        Point::new(tab.x + tab.width / 2, tab.y + tab.height / 2),
    );
    let before_log = h.app().log.len();
    h.click(point);
    assert!(
        !h.app().log[before_log..]
            .iter()
            .any(|message| matches!(message, Msg::TabDoubleClick(_))),
        "single click does not report a double-click"
    );
    let before_log = h.app().log.len();
    h.double_click(point);
    assert!(
        h.app().log[before_log..].contains(&Msg::TabDoubleClick("cpp".to_owned())),
        "double-click reports the document tab's panel id"
    );

    // A panel created with preview(true) reaches the host through dock_document;
    // changing it through DockPanel::set_preview syncs on the next UI pass.
    let (extra, _) = h.ui().dock_document(
        host,
        DockPanel::new("Preview.h").id("preview_doc").preview(true),
        panel_content("Preview"),
    );
    assert!(h.ui()[extra].is_preview());
    assert_eq!(h.ui()[host].is_panel_preview("preview_doc"), Some(true));
    h.ui()[extra].set_preview(false);
    h.render();
    assert_eq!(h.ui()[host].is_panel_preview("preview_doc"), Some(false));
}

#[test]
fn pinned_document_tabs_stay_left_and_are_never_previews() {
    let mut h = tab_harness();
    h.render();
    let host = h.app().host;
    let docs = h.app().docs.clone();

    // Pinning a preview promotes it, moves it left and clears the italic preview state.
    h.ui().set_panel_preview(docs[2], true);
    assert_eq!(h.ui()[host].is_panel_preview("doc2"), Some(true));
    h.ui().set_panel_tab_pinned(docs[2], true);
    assert_eq!(h.ui()[host].is_panel_tab_pinned("doc2"), Some(true));
    assert_eq!(h.ui()[host].is_panel_preview("doc2"), Some(false));
    assert!(h.ui()[docs[2]].is_tab_pinned());
    assert!(!h.ui()[docs[2]].is_preview());
    assert_eq!(
        h.ui()[host].document_order()[..3],
        ["doc2", "doc0", "doc1"],
        "a pinned tab moves to the left of the strip and keeps its order"
    );
    h.render();
    assert!(
        h.ui()[host].tab_close_rect("doc2").is_none(),
        "a pinned tab shows a pin instead of the close x"
    );
    let pin = h.ui()[host]
        .tab_pin_rect("doc2")
        .expect("pinned tab pin glyph");
    let active_before = h.ui()[host].active_document_id().map(str::to_owned);
    let log_before = h.app().log.len();
    h.click(tab_absolute(
        &h,
        Point::new(pin.x + pin.width / 2, pin.y + pin.height / 2),
    ));
    assert!(
        h.app().log[log_before..].contains(&TabMsg::TabPin("doc2".to_owned())),
        "clicking the pin glyph reports the panel"
    );
    assert_eq!(
        h.ui()[host].active_document_id().map(str::to_owned),
        active_before,
        "clicking the pin glyph does not activate the tab"
    );

    // A pinned tab cannot be turned back into a preview (neither host nor widget).
    h.ui().set_panel_preview(docs[2], true);
    assert_eq!(h.ui()[host].is_panel_preview("doc2"), Some(false));
    h.ui()[docs[2]].set_preview(true);
    assert!(!h.ui()[docs[2]].is_preview());

    // A second pin joins the pinned prefix after the first, leaving unpinned order alone.
    h.ui().set_panel_tab_pinned(docs[4], true);
    assert_eq!(
        h.ui()[host].document_order()[..4],
        ["doc2", "doc4", "doc0", "doc1"]
    );

    // Painting a pin marker changes the tab strip pixels.
    let before = h.render();
    h.ui().set_panel_tab_pinned(docs[4], false);
    let after = h.render();
    assert_ne!(
        before.pixels, after.pixels,
        "the pin marker and left ordering are visible"
    );
    assert_eq!(
        h.ui()[host].document_order()[..4],
        ["doc2", "doc4", "doc0", "doc1"],
        "unpinning keeps the tab after the remaining pinned tabs"
    );

    // Layout round-trip preserves pinned tabs and their stable ordering.
    h.ui().set_panel_tab_pinned(docs[0], true);
    let saved = h.ui().dock_layout(host).expect("a host");
    assert_eq!(
        saved
            .panels
            .iter()
            .find(|panel| panel.id == "doc0")
            .map(|panel| panel.pinned),
        Some(true)
    );
    h.ui().set_panel_tab_pinned(docs[0], false);
    h.ui().apply_dock_layout(host, &saved);
    assert_eq!(h.ui()[host].is_panel_tab_pinned("doc0"), Some(true));
    assert_eq!(h.ui()[host].is_panel_tab_pinned("doc2"), Some(true));
    assert_eq!(
        h.ui()[host].document_order()[..4],
        ["doc2", "doc0", "doc4", "doc1"]
    );
    assert_eq!(h.ui()[host].layout(), saved);
}

#[test]
fn split_documents_side_by_side_move_drag_activate_and_collapse() {
    let mut h = tab_harness();
    h.render();
    let host = h.app().host;
    let docs = h.app().docs.clone();
    assert!(!h.ui()[host].is_document_area_split());
    assert_eq!(h.ui()[host].active_document_id(), Some("doc0"));

    // Splitting moves the active document into a new right-hand group.
    assert!(h.ui().split_document_area(host));
    assert!(h.ui()[host].is_document_area_split());
    assert_eq!(h.ui()[host].document_group_count(), 2);
    assert_eq!(h.ui()[host].document_group_of("doc0"), Some(1));
    assert_eq!(h.ui()[host].document_group_of("doc1"), Some(0));
    assert_eq!(h.ui()[host].active_document_group(), 1);
    assert_eq!(h.ui()[host].active_document_id(), Some("doc0"));
    assert_eq!(h.ui()[host].active_document_id_in_group(0), Some("doc1"));
    assert_eq!(h.ui()[host].active_document_id_in_group(1), Some("doc0"));
    assert_eq!(h.ui()[host].document_group_order(0)[0], "doc1");
    assert_eq!(h.ui()[host].document_group_order(1), vec!["doc0"]);
    h.render();
    let left = h.widget_rect(docs[1]).expect("left group document");
    let right = h.widget_rect(docs[0]).expect("right group document");
    assert!(
        right.x > left.right(),
        "groups are side by side: {left:?} {right:?}"
    );
    assert!(left.width >= 120 && right.width >= 120);

    // F6 visits both document groups' active tabs.
    h.ui().focus(host);
    h.press_key(Key::F(6), Modifiers::NONE);
    assert_eq!(h.ui()[host].active_document_id(), Some("doc1"));
    assert_eq!(h.ui()[host].active_document_group(), 0);
    h.press_key(Key::F(6), Modifiers::NONE);
    assert_eq!(h.ui()[host].active_document_id(), Some("doc0"));
    assert_eq!(h.ui()[host].active_document_group(), 1);

    // Clicking inside the left group makes its active document the focused one.
    let left_rect = h.widget_rect(docs[1]).expect("left visible");
    let left_abs = h.widget_rect(host).expect("host").origin();
    h.click(Point::new(
        left_abs.x + (left_rect.x + left_rect.width / 2 - left_abs.x),
        left_abs.y + (left_rect.y + left_rect.height / 2 - left_abs.y),
    ));
    assert_eq!(h.ui()[host].active_document_id(), Some("doc1"));
    assert_eq!(h.ui()[host].active_document_group(), 0);

    // Dragging the splitter resizes both groups within the minimum width.
    let splitter = h.ui()[host].document_splitter_rect().expect("splitter");
    let host_origin = h.widget_rect(host).expect("host").origin();
    let width_before = h.widget_rect(docs[1]).expect("left").width;
    let from = host_origin + Point::new(splitter.x + 1, splitter.y + 30);
    h.drag(from, from + Point::new(30, 0));
    h.render();
    let width_after = h.widget_rect(docs[1]).expect("left").width;
    assert!(
        width_after >= width_before + 20,
        "dragging the document splitter grows the left group: {width_before} -> {width_after}"
    );
    assert!(h.app().log.contains(&TabMsg::LayoutChanged));

    // Move a tab to the other group programmatically, then back.
    assert!(h.ui().move_document_to_other_group(docs[1]));
    assert_eq!(h.ui()[host].document_group_of("doc1"), Some(1));
    assert_eq!(h.ui()[host].active_document_id(), Some("doc1"));
    assert!(h.ui().move_document_to_other_group(docs[1]));
    assert_eq!(h.ui()[host].document_group_of("doc1"), Some(0));

    // Move doc1 to the right so a cross-group tab drag leaves both groups non-empty.
    assert!(h.ui().move_document_to_other_group(docs[1]));
    h.render();
    // Drag the active right-group tab (doc1) into the left group's content.
    let tab = h.ui()[host]
        .tab_rect("doc1")
        .expect("right group active tab");
    let start = host_origin + Point::new(tab.x + tab.width / 2, tab.y + tab.height / 2);
    let left_active_id = h.ui()[host]
        .active_document_id_in_group(0)
        .expect("left active document")
        .to_owned();
    let index: usize = left_active_id
        .strip_prefix("doc")
        .and_then(|number| number.parse().ok())
        .expect("docN id");
    let target_doc = h
        .widget_rect(docs[index])
        .expect("left group active document");
    let target = host_origin
        + Point::new(
            target_doc.x + target_doc.width / 2,
            target_doc.y + target_doc.height / 2,
        );
    h.pointer_move(start);
    h.pointer_down();
    h.pointer_move(target);
    assert!(
        h.ui()[host].drop_rect().is_some(),
        "dragging a tab over the other group shows a drop guide"
    );
    h.pointer_up();
    h.render();
    assert_eq!(h.ui()[host].document_group_of("doc1"), Some(0));
    assert_eq!(h.ui()[host].document_group_of("doc0"), Some(1));
    assert!(h.ui()[host].is_document_area_split());
    assert_eq!(h.ui()[host].active_document_id(), Some("doc1"));

    // Closing the right group's only document collapses the split, keeping both groups'
    // remaining documents in the left strip.
    h.ui().remove_panel(docs[0]);
    assert!(!h.ui()[host].is_document_area_split());
    assert_eq!(h.ui()[host].document_group_count(), 1);
    assert_eq!(h.ui()[host].document_group_of("doc1"), Some(0));
    assert_eq!(h.ui()[host].active_document_id(), Some("doc1"));

    // Split again and close it explicitly: the right group merges back after the left.
    let left_order: Vec<String> = h.ui()[host]
        .document_group_order(0)
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert!(h.ui().split_document_area(host));
    let moved = h.ui()[host].active_document_id().unwrap().to_owned();
    assert!(h.ui().unsplit_document_area(host));
    assert!(!h.ui()[host].is_document_area_split());
    let merged: Vec<String> = h.ui()[host]
        .document_order()
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert!(merged.contains(&moved));
    for id in &left_order {
        assert!(merged.contains(id));
    }
    assert_eq!(h.ui()[host].active_document_id(), Some(moved.as_str()));
}

#[test]
fn split_document_layout_round_trips_and_keeps_pinned_tabs() {
    let mut h = tab_harness();
    h.render();
    let host = h.app().host;
    let docs = h.app().docs.clone();
    h.ui().set_panel_tab_pinned(docs[3], true);
    assert!(h.ui().split_document_area(host));
    assert!(!h.ui().split_document_area(host), "already split");
    let saved = h.ui().dock_layout(host).expect("a host");
    assert!(
        saved
            .groups
            .iter()
            .filter(|group| group.side == DockSide::Centre)
            .count()
            == 2,
        "a split layout saves both document groups"
    );
    assert_eq!(
        saved
            .panels
            .iter()
            .find(|panel| panel.id == "doc3")
            .map(|panel| panel.pinned),
        Some(true)
    );
    h.ui().unsplit_document_area(host);
    assert!(!h.ui()[host].is_document_area_split());
    h.ui().reset_dock_layout(host);
    h.ui().apply_dock_layout(host, &saved);
    assert!(h.ui()[host].is_document_area_split());
    assert_eq!(
        h.ui()[host].document_group_of("doc0"),
        saved
            .panels
            .iter()
            .find(|panel| panel.id == "doc0")
            .map(|panel| panel.group as usize)
    );
    assert_eq!(h.ui()[host].is_panel_tab_pinned("doc3"), Some(true));
    assert_eq!(h.ui()[host].active_document_id(), Some("doc0"));
    assert_eq!(h.ui()[host].layout(), saved);

    // A single-document split is refused: there is no second document to show.
    let mut single = Harness::<TabApp>::new(640, 460).expect("a GPU adapter");
    let single_host = single.app().host;
    let single_docs = single.app().docs.clone();
    for doc in single_docs.iter().skip(1) {
        single.ui().remove_panel(*doc);
    }
    assert!(!single.ui().split_document_area(single_host));
    assert!(!single.ui().move_document_to_other_group(single_docs[0]));
    assert!(!single.ui()[single_host].is_document_area_split());
}

#[test]
fn panel_badges_show_on_tabs_auto_hide_and_accessible_names() {
    let mut h = harness();
    let host = h.app().host;
    let messages = h.app().messages;
    let project = h.app().project;
    h.ui().dock_to(project, None, DockSide::Bottom);
    h.render();
    let plain_tab = h.ui()[host].tab_rect("messages").expect("bottom tab");
    h.ui().set_panel_badge(
        messages,
        Some(
            DockBadge::count(22)
                .kind(BadgeKind::Error)
                .accessible("22 errors, 59 warnings"),
        ),
    );
    h.render();
    assert_eq!(
        h.ui()[host].panel_badge("messages").map(DockBadge::text),
        Some("22")
    );
    let badge_tab = h.ui()[host].tab_rect("messages").expect("bottom tab");
    assert!(
        badge_tab.width > plain_tab.width,
        "badge widens the tab: {plain_tab:?} -> {badge_tab:?}"
    );
    let accessible = h.accessible(messages).expect("panel accessible");
    assert_eq!(accessible.name, "Messages, 22 errors, 59 warnings");

    // The badge stays on the auto-hide tab after collapsing the panel.
    assert!(h.ui().set_panel_auto_hidden(messages, true));
    h.render();
    let pinned = h.ui()[host]
        .auto_hide_rect("messages")
        .expect("auto-hide tab");
    assert!(
        pinned.width > plain_tab.width || pinned.width >= 30,
        "the auto-hide tab keeps room for its badge: {pinned:?}"
    );
    assert_eq!(
        h.ui()[host].panel_badge("messages").map(DockBadge::text),
        Some("22")
    );

    // Removing the badge restores the plain tab and accessible name.
    h.ui().set_panel_badge(messages, None);
    h.render();
    assert!(h.ui()[host].panel_badge("messages").is_none());
    let accessible = h.accessible(messages).expect("panel accessible");
    assert_eq!(accessible.name, "Messages");
}

/// Counts pixels with a strong red component inside `rect` (the error badge's ink/fill).
fn red_pixels(image: &Screenshot, rect: Rect) -> usize {
    let mut count = 0;
    for y in rect.y.max(0)..rect.bottom().min(image.height as i32) {
        for x in rect.x.max(0)..rect.right().min(image.width as i32) {
            let [r, g, b, a] = image.pixel(x as u32, y as u32);
            if a > 0 && r > 120 && r > g.saturating_add(40) && r > b.saturating_add(40) {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn badge_shows_in_a_caption_only_without_a_tab_strip() {
    let mut h = harness();
    let host = h.app().host;
    let project = h.app().project;
    let messages = h.app().messages;
    h.ui().set_panel_badge(
        project,
        Some(
            DockBadge::count(22)
                .kind(BadgeKind::Error)
                .accessible("22 errors"),
        ),
    );
    h.ui().activate_panel(project);
    h.render();
    let image = h.render();
    let host_rect = h.widget_rect(host).expect("host rect");
    let desktop = |rect: Rect| {
        Rect::new(
            host_rect.x + rect.x,
            host_rect.y + rect.y,
            rect.width,
            rect.height,
        )
    };
    // Project shares the left group with Object Inspector: the bottom tab shows the badge.
    let tab = desktop(h.ui()[host].tab_rect("project").expect("project tab"));
    assert!(
        red_pixels(&image, tab) > 0,
        "the tab shows the error badge: {tab:?}"
    );
    // The active panel's own tool caption must not repeat it while the tab strip exists.
    let panel = h.widget_rect(project).expect("project panel");
    let caption = Rect::new(panel.x, panel.y, panel.width, 22);
    assert_eq!(
        red_pixels(&image, caption),
        0,
        "the tool caption omits the badge when a tab strip shows it"
    );

    // A panel alone in its group has no tab strip, so its tool caption is the only title bar.
    h.ui().set_panel_badge(
        messages,
        Some(
            DockBadge::count(7)
                .kind(BadgeKind::Error)
                .accessible("7 errors"),
        ),
    );
    h.render();
    let image = h.render();
    let panel = h.widget_rect(messages).expect("messages panel");
    let caption = Rect::new(panel.x, panel.y, panel.width, 22);
    assert!(
        red_pixels(&image, caption) > 0,
        "a panel alone in its group shows the badge in its title bar"
    );

    // An auto-hidden panel sliding out as a flyout has no tab strip either.
    pin_panel(&mut h, "messages");
    h.render();
    let strip = h.ui()[host]
        .auto_hide_rect("messages")
        .expect("auto-hide tab");
    let strip = desktop(strip);
    let image = h.render();
    assert!(
        red_pixels(&image, strip) > 0,
        "the auto-hide tab keeps the badge"
    );
    let center = Point::new(strip.x + strip.width / 2, strip.y + strip.height / 2);
    h.click(center);
    h.render();
    let flyout = h.widget_rect(messages).expect("flyout panel");
    let flyout_caption = Rect::new(flyout.x, flyout.y, flyout.width, 22);
    let image = h.render();
    assert!(
        red_pixels(&image, flyout_caption) > 0,
        "the flyout title bar shows the badge"
    );
}

#[test]
fn squeezed_tabs_shorten_captions_before_their_badges() {
    let mut h = harness();
    let host = h.app().host;
    let messages = h.app().messages;
    let project = h.app().project;
    h.ui().dock_to(project, None, DockSide::Bottom);
    h.render();
    for panel in [messages, project] {
        h.ui()
            .set_panel_badge(panel, Some(DockBadge::count(120).accessible("120 items")));
    }
    h.render();
    let first = h.ui()[host].tab_rect("messages").expect("messages tab");
    let second = h.ui()[host].tab_rect("project").expect("project tab");
    assert!(first.width > 30 && second.width > 30);
    assert!(second.x >= first.right(), "tabs stay side by side");
}
