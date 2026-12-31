//! Bevel Spy driven through the headless harness: the window tree's labels and expansion,
//! the finder's live drag, the property pages, logging start/stop and the timer stopping, the
//! message-group filter, Clear, and snapshots of the frame, the finder and Message Options.

use std::time::Duration;

use bevel::testing::Harness;
use bevel::{Key, Modifiers, NodeId, Point, Scheme, ScrollBars};

use super::{
    ChildKind, FINDER_BOX, Msg, OutputOption, PROPERTY_TABS, Spy, ThemeChoice, WINDOW_SIZE,
    map_preview,
};
use crate::model::{EDITOR_FRAME, MessageGroup};

fn harness() -> Harness<Spy> {
    let mut h = Harness::new(WINDOW_SIZE.0, WINDOW_SIZE.1).expect("a GPU adapter");
    // Let the workspace canvas's first on_resize message through, as a real event loop does.
    h.send(Msg::Ignore);
    h
}

fn window_node(h: &Harness<Spy>, hwnd: u32) -> NodeId {
    h.app()
        .window_nodes
        .iter()
        .find(|(_, candidate)| *candidate == hwnd)
        .map(|(node, _)| *node)
        .expect("a node for the window")
}

fn tree(h: &Harness<Spy>) -> bevel::Handle<bevel::TreeView<Msg>> {
    h.app().tree_handle(ChildKind::Windows).expect("the tree")
}

/// A fixed dialog's client rectangle for an outer rectangle in `theme`.
fn client_rect(outer: bevel::Rect, theme: Option<&bevel::Theme>) -> bevel::Rect {
    let (border, top) = match theme {
        Some(theme) if theme.metrics().fixed_caption_height > 0 => {
            let metrics = theme.metrics();
            (
                metrics.fixed_border_width.max(1),
                metrics.fixed_caption_height,
            )
        }
        _ => (3, 22),
    };
    bevel::Rect::new(
        outer.x + border,
        outer.y + top,
        (outer.width - 2 * border).max(0),
        (outer.height - border - top).max(0),
    )
}

#[test]
fn windows_tree_labels_and_expansion() {
    let mut h = harness();
    let tree = tree(&h);
    let roots = h.ui()[tree].roots().to_vec();
    assert_eq!(roots.len(), 1);
    let desktop = roots[0];
    assert_eq!(h.ui()[tree].caption(desktop), Some("Desktop"));
    assert!(h.ui()[tree].is_expanded(desktop), "the desktop starts open");

    let editor = window_node(&h, EDITOR_FRAME);
    assert_eq!(
        h.ui()[tree].caption(editor),
        Some("Window 000A01F2 \"Document1 - Lumen Editor\" LumenFrame")
    );
    assert!(h.ui()[tree].is_expanded(editor), "the editor starts open");

    // A nested button keeps the same label shape.
    let open = window_node(&h, 0x000a_01f8);
    assert_eq!(
        h.ui()[tree].caption(open),
        Some("Window 000A01F8 \"Open\" LumenButton")
    );

    // Tree > Collapse All closes every node, and Expand All opens them again.
    h.send(Msg::CollapseAll);
    assert!(!h.ui()[tree].is_expanded(desktop));
    assert!(!h.ui()[tree].is_expanded(editor));
    h.send(Msg::ExpandAll);
    assert!(h.ui()[tree].is_expanded(desktop));
    assert!(h.ui()[tree].is_expanded(editor));

    // Selecting a node updates the status bar and the remembered window.
    h.send(Msg::TreeSelection(
        ChildKind::Windows,
        Some(window_node(&h, 0x000c_0408)),
    ));
    assert_eq!(h.app().selected, 0x000c_0408);
}

#[test]
fn finder_drag_updates_the_fields_live() {
    let mut h = harness();
    h.send(Msg::FindOpen);
    let canvas = h.app().find.as_ref().expect("the finder is open").canvas;
    let rect = h.widget_rect(canvas).expect("the finder canvas is shown");

    let finder = Point::new(
        rect.x + FINDER_BOX.x + FINDER_BOX.width / 2,
        rect.y + FINDER_BOX.y + FINDER_BOX.height / 2,
    );
    // The centre of the Lumen Editor frame in the inline preview.
    let preview = map_preview(bevel::Rect::new(64, 48, 700, 520));
    let editor = Point::new(
        rect.x + preview.x + preview.width / 2,
        rect.y + preview.y + preview.height / 2,
    );

    h.pointer_move(finder);
    h.pointer_down();
    assert!(h.app().find.as_ref().is_some_and(|find| find.dragging));
    h.pointer_move(editor);
    assert_eq!(
        h.app().find.as_ref().and_then(|find| find.hit),
        Some(EDITOR_FRAME),
        "the drag selects the frame under the pointer"
    );

    let (handle, caption, class, style, rect_field) = {
        let find = h.app().find.as_ref().expect("the finder");
        (find.handle, find.caption, find.class, find.style, find.rect)
    };
    assert_eq!(h.ui()[handle].text(), "000A01F2");
    assert_eq!(h.ui()[caption].text(), "Document1 - Lumen Editor");
    assert_eq!(h.ui()[class].text(), "LumenFrame");
    assert_eq!(h.ui()[style].text(), "00CF0000");
    assert!(h.ui()[rect_field].text().starts_with("(64,48)-(764,568)"));

    // Moving to another previewed frame updates the same fields while the button is held.
    let shell = map_preview(bevel::Rect::new(420, 300, 420, 300));
    let shell = Point::new(
        rect.x + shell.x + shell.width / 2,
        rect.y + shell.y + shell.height / 2,
    );
    h.pointer_move(shell);
    assert_eq!(
        h.app().find.as_ref().and_then(|find| find.hit),
        Some(0x000b_0302)
    );
    let (caption, handle) = {
        let find = h.app().find.as_ref().expect("the finder");
        (find.caption, find.handle)
    };
    assert_eq!(h.ui()[caption].text(), "Shell Window");

    h.pointer_up();
    assert!(!h.app().find.as_ref().expect("the finder").dragging);
    assert_eq!(
        h.ui()[handle].text(),
        "000B0302",
        "the release keeps the found window"
    );
}

#[test]
fn finder_focus_stays_on_the_default_button() {
    let mut h = harness();
    h.send(Msg::FindOpen);
    let (canvas, handle, ok) = {
        let find = h.app().find.as_ref().expect("the finder is open");
        (find.canvas, find.handle, find.buttons[0])
    };
    assert!(
        h.has_focus(ok),
        "the OK button starts focused, not the read-only Handle field"
    );
    assert!(
        !h.has_focus(handle),
        "the read-only Handle field must not take the focus"
    );

    let rect = h.widget_rect(canvas).expect("the finder canvas is shown");
    let finder = Point::new(
        rect.x + FINDER_BOX.x + FINDER_BOX.width / 2,
        rect.y + FINDER_BOX.y + FINDER_BOX.height / 2,
    );
    let preview = map_preview(bevel::Rect::new(64, 48, 700, 520));
    let editor = Point::new(
        rect.x + preview.x + preview.width / 2,
        rect.y + preview.y + preview.height / 2,
    );
    h.pointer_move(finder);
    h.pointer_down();
    h.pointer_move(editor);
    assert!(
        h.has_focus(ok),
        "the finder drag keeps the OK button focused"
    );
    assert!(
        !h.has_focus(handle),
        "no caret appears in the read-only Handle field after the drag"
    );
    h.pointer_up();
}

#[test]
fn finder_children_fit_the_client_in_every_theme() {
    let mut h = harness();
    for theme in [ThemeChoice::Classic, ThemeChoice::Xp, ThemeChoice::Vista] {
        h.send(Msg::Theme(theme));
        h.send(Msg::FindOpen);
        h.render();
        let (form, labels, edits, radios, check, buttons, canvas) = {
            let find = h.app().find.as_ref().expect("the finder is open");
            (
                find.form,
                find.labels.clone(),
                find.edits.clone(),
                find.radios.clone(),
                find.check,
                find.buttons.clone(),
                find.canvas,
            )
        };
        let outer = h.form_rect(form).expect("the dialog is placed");
        let theme_ref = h.ui().theme();
        let client = client_rect(outer, theme_ref);
        let mut rects = Vec::new();
        for handle in labels {
            rects.push(h.widget_rect(handle).expect("a label is laid out"));
        }
        for handle in edits {
            rects.push(h.widget_rect(handle).expect("an edit is laid out"));
        }
        for handle in radios {
            rects.push(h.widget_rect(handle).expect("a radio is laid out"));
        }
        rects.push(h.widget_rect(check).expect("the check box is laid out"));
        for handle in buttons {
            rects.push(h.widget_rect(handle).expect("a button is laid out"));
        }
        rects.push(h.widget_rect(canvas).expect("the canvas is laid out"));
        for rect in &rects {
            assert!(
                rect.x >= client.x
                    && rect.y >= client.y
                    && rect.right() <= client.right()
                    && rect.bottom() <= client.bottom(),
                "{theme:?}: {rect:?} is outside the client {client:?}"
            );
        }
        let help = h.widget_rect(find_button(&h)).expect("the Help button");
        assert!(
            client.right() - help.right() >= 7,
            "{theme:?}: the button row keeps a 7 px right margin"
        );
        assert!(
            client.bottom() - help.bottom() >= 7,
            "{theme:?}: the button row keeps a 7 px bottom margin"
        );
        h.send(Msg::FindClose);
    }
}

fn find_button(h: &Harness<Spy>) -> bevel::Handle<bevel::Button<Msg>> {
    h.app().find.as_ref().expect("the finder").buttons[2]
}

#[test]
fn messages_log_uses_the_window_colour_and_scrolls_both_ways() {
    let mut h = harness();
    h.send(Msg::Activate(ChildKind::Messages));
    let memo = h.app().log_handle().expect("the log memo");
    assert_eq!(h.ui()[memo].scroll_bars_value(), ScrollBars::Both);
    assert!(!h.ui()[memo].word_wrap_on());
    assert!(h.ui()[memo].has_window_background());

    // The empty text area is the scheme's window colour in every theme.
    h.ui()[memo].set_text("");
    for theme in [ThemeChoice::Classic, ThemeChoice::Xp, ThemeChoice::Vista] {
        h.send(Msg::Theme(theme));
        let rect = h.widget_rect(memo).expect("the memo is laid out");
        let image = h.render();
        let pixel = image.pixel((rect.x + rect.width / 2) as u32, (rect.y + 30) as u32);
        let window = h.ui().scheme().window;
        assert_eq!(
            (pixel[0], pixel[1], pixel[2]),
            (window.r, window.g, window.b),
            "{theme:?}: the log pane uses COLOR_WINDOW"
        );
    }

    // A line wider than the pane has a horizontal extent and can scroll clear of the
    // vertical bar.
    h.send(Msg::Theme(ThemeChoice::Classic));
    h.ui()[memo].set_text("L".repeat(400));
    h.focus_widget(memo);
    h.press_key(Key::End, Modifiers::NONE);
    assert!(
        h.ui()[memo].scroll_position().x > 0,
        "the horizontal scroll bar has the line's extent"
    );
}

#[test]
fn mdi_captions_are_active_and_inactive_in_every_theme() {
    let mut h = harness();
    h.send(Msg::Activate(ChildKind::Messages));
    h.send(Msg::Tile);
    for theme in [ThemeChoice::Classic, ThemeChoice::Xp, ThemeChoice::Vista] {
        h.send(Msg::Theme(theme));
        let (windows_caption, messages_caption) = {
            let windows = h
                .app()
                .children
                .iter()
                .find(|child| child.kind == ChildKind::Windows)
                .expect("the Windows child");
            let messages = h
                .app()
                .children
                .iter()
                .find(|child| child.kind == ChildKind::Messages)
                .expect("the Messages child");
            (windows.caption, messages.caption)
        };
        let windows = h.widget_rect(windows_caption).expect("the Windows caption");
        let messages = h
            .widget_rect(messages_caption)
            .expect("the Messages caption");
        let image = h.render();
        let scheme = h.ui().scheme().clone();
        let inactive = image.pixel(
            (windows.x + windows.width / 2) as u32,
            (windows.y + 1) as u32,
        );
        let active = image.pixel(
            (messages.x + messages.width / 2) as u32,
            (messages.y + 1) as u32,
        );
        assert_eq!(
            (inactive[0], inactive[1], inactive[2]),
            (
                scheme.inactive_caption.r,
                scheme.inactive_caption.g,
                scheme.inactive_caption.b
            ),
            "{theme:?}: the inactive caption is inactive-coloured"
        );
        assert_eq!(
            (active[0], active[1], active[2]),
            (
                scheme.active_caption.r,
                scheme.active_caption.g,
                scheme.active_caption.b
            ),
            "{theme:?}: the active caption is active-coloured"
        );
    }
}

#[test]
fn properties_tabs_show_styles_children_and_process() {
    let mut h = harness();
    h.send(Msg::PropertiesOpen(EDITOR_FRAME));
    let props = h.app().properties.as_ref().expect("the property dialog");
    let pages = props.pages;
    assert_eq!(h.ui()[pages].page_count(), PROPERTY_TABS.len());
    assert_eq!(h.ui()[pages].selected_index(), 0);

    h.send(Msg::PropertiesTab(1));
    assert_eq!(h.ui()[pages].selected_index(), 1);
    let styles = h.app().properties.as_ref().expect("properties").styles;
    let style_rows: Vec<String> = (0..h.ui()[styles].len())
        .map(|row| h.ui()[styles].text(row))
        .collect();
    assert!(style_rows.iter().any(|row| row.starts_with("WS_CAPTION")));
    assert!(style_rows.iter().any(|row| row.starts_with("WS_SYSMENU")));
    let ex = h.app().properties.as_ref().expect("properties").ex_styles;
    assert!(!h.ui()[ex].is_empty(), "the frame has an extended style");

    h.send(Msg::PropertiesTab(2));
    let windows = h.app().properties.as_ref().expect("properties").windows;
    let children: Vec<String> = (0..h.ui()[windows].len())
        .map(|row| h.ui()[windows].text(row))
        .collect();
    assert!(children.iter().any(|row| row.contains("LumenClient")));

    h.send(Msg::PropertiesTab(3));
    let class_name = h.app().properties.as_ref().expect("properties").class_name;
    assert_eq!(h.ui()[class_name].text(), "LumenFrame");

    h.send(Msg::PropertiesTab(4));
    let process = h
        .app()
        .properties
        .as_ref()
        .expect("properties")
        .process_name;
    assert_eq!(h.ui()[process].text(), "Lumen Editor");

    // Synchronize re-reads the model and still leaves the pages open.
    h.send(Msg::PropertiesSync);
    assert_eq!(h.app().message, "Window properties synchronized");
    h.send(Msg::PropertiesClose);
    assert!(h.app().properties.is_none());

    // A child window's Styles page lists WS_CHILD.
    h.send(Msg::PropertiesOpen(0x000a_01f4));
    h.send(Msg::PropertiesTab(1));
    let styles = h.app().properties.as_ref().expect("properties").styles;
    let rows: Vec<String> = (0..h.ui()[styles].len())
        .map(|row| h.ui()[styles].text(row))
        .collect();
    assert!(rows.iter().any(|row| row.starts_with("WS_CHILD")));
    assert!(rows.iter().any(|row| row.starts_with("WS_VISIBLE")));
}

#[test]
fn logging_starts_and_the_timer_stops() {
    let mut h = harness();
    assert!(h.app().logging_timer.is_none());
    let seeded = h.app().log.len();
    assert_eq!(seeded, 12, "the log opens with deterministic lines");

    h.send(Msg::ToggleLogging);
    assert!(h.app().logging_timer.is_some());
    let started = h.app().log.len();
    assert!(started > seeded, "starting adds a couple of lines");

    h.run_timers_after(Duration::from_millis(200));
    let ticked = h.app().log.len();
    assert!(ticked > started, "the timer appends messages");

    h.send(Msg::ToggleLogging);
    assert!(
        h.app().logging_timer.is_none(),
        "stopping kills the app timer"
    );
    let stopped = h.app().log.len();
    h.run_timers_after(Duration::from_secs(2));
    assert_eq!(
        h.app().log.len(),
        stopped,
        "no timer, no redraw and no new messages while paused"
    );
}

#[test]
fn message_filter_and_clear() {
    let mut h = harness();
    h.send(Msg::Activate(ChildKind::Messages));
    let memo = h.app().log_handle().expect("the messages child has a memo");

    h.send(Msg::ClearLog);
    assert!(h.app().log.is_empty());
    assert_eq!(h.ui()[memo].text(), "");

    // Turning the Mouse group off must keep every generated entry out of it.
    h.send(Msg::OptionsGroup(MessageGroup::Mouse, false));
    assert!(!h.app().groups[MessageGroup::Mouse.index()]);
    h.send(Msg::ToggleLogging);
    for _ in 0..6 {
        h.run_timers_after(Duration::from_millis(200));
    }
    assert!(!h.app().log.is_empty());
    assert!(
        h.app()
            .log
            .iter()
            .all(|entry| entry.group != MessageGroup::Mouse)
    );
    assert!(
        !h.ui()[memo].text().contains("WM_MOUSEMOVE"),
        "the filtered message is absent from the memo"
    );

    // All groups off generates nothing at all.
    h.send(Msg::OptionsGroupsAll(false));
    let before = h.app().log.len();
    h.run_timers_after(Duration::from_millis(200));
    assert_eq!(h.app().log.len(), before);
    h.send(Msg::OptionsGroupsAll(true));

    // Raw parameters switch the line format, and line numbers tick the memo gutter.
    h.send(Msg::OptionsOutput(OutputOption::RawParams, true));
    assert!(h.app().output_raw);
    let line = h.app().log.last().expect("a line").format(false);
    assert!(line.contains("WM_"));
    h.send(Msg::OptionsOutput(OutputOption::LineNumbers, true));
    assert!(h.ui()[memo].line_numbers_on());

    h.send(Msg::ClearLog);
    assert!(h.app().log.is_empty());
    assert_eq!(h.ui()[memo].text(), "");
}

#[test]
fn renders_in_every_theme() {
    let mut h = harness();
    h.send(Msg::Activate(ChildKind::Messages));
    h.send(Msg::Tile);
    // Both children are in the frame: the window tree and the seeded message log.
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("spy_classic");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("spy_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("spy_vista");

    // The finder mid-drag, in Classic.
    h.send(Msg::Theme(ThemeChoice::Classic));
    h.send(Msg::FindOpen);
    let canvas = h.app().find.as_ref().expect("the finder").canvas;
    let rect = h.widget_rect(canvas).expect("the finder canvas");
    let finder = Point::new(
        rect.x + FINDER_BOX.x + FINDER_BOX.width / 2,
        rect.y + FINDER_BOX.y + FINDER_BOX.height / 2,
    );
    let preview = map_preview(bevel::Rect::new(64, 48, 700, 520));
    let editor = Point::new(
        rect.x + preview.x + preview.width / 2,
        rect.y + preview.y + preview.height / 2,
    );
    h.pointer_move(finder);
    h.pointer_down();
    h.pointer_move(editor);
    h.assert_snapshot("spy_find");
    h.pointer_up();
    h.send(Msg::FindClose);

    // Message Options in XP.
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.send(Msg::OptionsOpen);
    h.send(Msg::OptionsTab(1));
    h.assert_snapshot("spy_options");
}

#[test]
fn keyboard_shortcuts_open_the_finder_and_toggle_logging() {
    let mut h = harness();
    h.press_key(
        Key::F(3),
        Modifiers {
            alt: true,
            ..Modifiers::NONE
        },
    );
    assert!(h.app().find.is_some(), "Alt+F3 opens Window Search");
    h.send(Msg::FindClose);

    h.press_key(Key::F(8), Modifiers::NONE);
    assert!(h.app().logging_timer.is_some(), "F8 starts logging");
    h.press_key(Key::F(8), Modifiers::NONE);
    assert!(h.app().logging_timer.is_none(), "F8 stops it again");

    let before = h.app().log.len();
    h.press_key(Key::Delete, Modifiers::NONE);
    assert!(h.app().log.is_empty());
    assert!(before > 0);
}
