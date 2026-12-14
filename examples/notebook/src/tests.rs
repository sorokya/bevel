//! Bevel Notebook driven through the headless harness: the Win32 MDI arrangements, activation
//! by click and Ctrl+F6, maximize/minimize state, Ctrl+F4, the Window menu list and snapshots
//! of the cascaded, maximized, tiled and icon arrangements in every theme.

use bevel::testing::Harness;
use bevel::{Key, Modifiers, Point, Rect, Scheme};

use super::{CLIENT_SIZE, Msg, Notebook, STARTER, ThemeChoice, WINDOW_SIZE};
use bevel::MdiWindowState;

fn harness() -> Harness<Notebook> {
    let mut h = Harness::new(WINDOW_SIZE.0, WINDOW_SIZE.1).expect("a GPU adapter");
    h.send(Msg::Ignore);
    h
}

fn windows(h: &mut Harness<Notebook>) -> Vec<bevel::MdiWindowInfo> {
    let host = h.app().host;
    h.ui().mdi_windows(host)
}

fn active(h: &mut Harness<Notebook>) -> bevel::MdiWindowId {
    let host = h.app().host;
    h.ui()[host].active_window().expect("a window is active")
}

/// The desktop rectangle of a child's frame.
fn child_rect(h: &Harness<Notebook>, index: usize) -> Rect {
    let child = h.app().docs[index].child;
    h.widget_rect(child).expect("the child is shown")
}

/// A point on the caption in the middle of the frame (away from the icon and buttons).
fn caption_point(rect: Rect) -> Point {
    Point::new(rect.x + rect.width / 2, rect.y + 8)
}

#[test]
fn a_childs_icon_opens_its_window_menu() {
    let mut h = harness();
    let index = windows(&mut h).iter().position(|w| w.active).unwrap();
    let rect = child_rect(&h, index);
    let before = windows(&mut h).len();
    h.click(Point::new(rect.x + 10, rect.y + 10));
    assert!(h.ui().has_popup());
    let captions: Vec<String> = h
        .menu_items()
        .into_iter()
        .map(|(caption, _)| caption)
        .filter(|caption| !caption.is_empty())
        .collect();
    assert_eq!(
        captions,
        [
            "&Restore",
            "&Move",
            "&Size",
            "Mi&nimize",
            "Ma&ximize",
            "&Close",
            "&Next"
        ]
    );
    // End selects Next, Up moves to Close, Enter asks the app to close the child.
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key(Key::Up, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(windows(&mut h).len(), before - 1);
}

#[test]
fn cascade_and_tile_use_win32_geometry() {
    let mut h = harness();
    h.send(Msg::Cascade);
    let host = h.widget_rect(h.app().host).expect("the host");
    let client = Rect::new(host.x + 2, host.y + 2, host.width - 4, host.height - 4);
    let rects: Vec<Rect> = (0..STARTER.len()).map(|i| child_rect(&h, i)).collect();
    let expected_width = client.width * 3 / 4;
    let expected_height = client.height * 3 / 4;
    for (index, rect) in rects.iter().enumerate() {
        assert_eq!(
            rect.size(),
            bevel::Size::new(expected_width, expected_height)
        );
        // Classic: a caption of 18 plus a frame of 4 pixels.
        assert_eq!(rect.x, client.x + index as i32 * 22, "cascade x");
        assert_eq!(rect.y, client.y + index as i32 * 22, "cascade y");
    }

    // Tile Vertical: two columns and two rows, each half the client.
    h.send(Msg::TileVertical);
    let rects: Vec<Rect> = (0..STARTER.len()).map(|i| child_rect(&h, i)).collect();
    assert_eq!(
        rects[0],
        Rect::new(client.x, client.y, client.width / 2, client.height / 2)
    );
    assert_eq!(
        rects[1],
        Rect::new(
            client.x + client.width / 2,
            client.y,
            client.width - client.width / 2,
            client.height / 2
        )
    );
    assert_eq!(rects[2].y, client.y + client.height / 2);

    // Tile Horizontal with three children: a 2×2 grid with one empty cell.
    let third = windows(&mut h)[2].id;
    h.send(Msg::CloseWindow(third));
    h.send(Msg::TileHorizontal);
    let rects: Vec<Rect> = (0..3).map(|i| child_rect(&h, i)).collect();
    assert_eq!(rects[0].x, client.x);
    assert_eq!(rects[1].x, client.x + client.width / 2);
    assert_eq!(rects[0].width, client.width / 2);
    assert_eq!(rects[2].y, client.y + client.height / 2);
    assert_eq!(rects[2].width, client.width / 2);
}

#[test]
fn click_and_ctrl_f6_activate_windows() {
    let mut h = harness();
    assert_eq!(windows(&mut h)[3].id, active(&mut h));
    // Clicking a caption activates and raises its window.
    let second = child_rect(&h, 1);
    h.click(caption_point(second));
    assert_eq!(windows(&mut h)[1].id, active(&mut h));
    assert!(windows(&mut h)[1].active);

    // Clicking a content widget activates too. Tiled windows do not overlap, so the memo
    // under the pointer is unambiguously the third document's.
    h.send(Msg::TileVertical);
    let memo = h.app().docs[2].memo;
    h.click_widget(memo);
    assert_eq!(windows(&mut h)[2].id, active(&mut h));

    // Ctrl+F6 and Ctrl+Shift+F6 cycle in creation order, from wherever the focus is.
    h.focus_widget(h.app().docs[2].memo);
    h.press_key(
        Key::F(6),
        Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(windows(&mut h)[3].id, active(&mut h));
    h.press_key(
        Key::F(6),
        Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(windows(&mut h)[2].id, active(&mut h));

    // Clicking an inactive window's caption activates it; the rest draw inactive.
    let first = child_rect(&h, 0);
    h.click(caption_point(first));
    assert_eq!(windows(&mut h)[0].id, active(&mut h));
    assert_eq!(
        windows(&mut h)
            .iter()
            .filter(|window| window.active)
            .count(),
        1
    );
}

#[test]
fn maximize_moves_the_buttons_into_the_menu_bar() {
    let mut h = harness();
    let id = windows(&mut h)[1].id;
    h.send(Msg::SelectWindow(id));
    let second = child_rect(&h, 1);
    h.double_click(caption_point(second));
    let host = h.widget_rect(h.app().host).unwrap();
    let client = Rect::new(host.x + 2, host.y + 2, host.width - 4, host.height - 4);
    let main = h.app().main;
    assert_eq!(windows(&mut h)[1].state, MdiWindowState::Maximized);
    assert_eq!(
        child_rect(&h, 1),
        client,
        "a maximized child loses its frame"
    );
    assert_eq!(
        h.ui().form_caption(main),
        Some("Bevel Notebook - [Untitled2]")
    );
    assert_eq!(h.ui().menu_bar_button_count(main), 3);
    assert!(h.ui().menu_bar_has_icon(main));

    // The menu bar's Restore button is hit-tested through the menu bar: clicking it
    // restores the frame and clears the menu-bar controls.
    let toolbar = h.widget_rect(h.app().toolbar).expect("the toolbar");
    h.click(Point::new(host.right() - 27, toolbar.y - 9));
    assert_eq!(windows(&mut h)[1].state, MdiWindowState::Normal);
    assert_eq!(h.ui().form_caption(main), Some("Bevel Notebook"));
    assert_eq!(h.ui().menu_bar_button_count(main), 0);
    assert!(!h.ui().menu_bar_has_icon(main));
    assert_ne!(child_rect(&h, 1), client);
}

#[test]
fn minimize_and_arrange_icons_lay_bars_along_the_bottom() {
    let mut h = harness();
    for index in 0..2 {
        let id = windows(&mut h)[index].id;
        h.send(Msg::SelectWindow(id));
        h.send(Msg::MinimizeActive);
        assert_eq!(windows(&mut h)[index].state, MdiWindowState::Minimized);
    }
    h.send(Msg::ArrangeIcons);
    let host = h.widget_rect(h.app().host).unwrap();
    let bars: Vec<Rect> = (0..2).map(|i| child_rect(&h, i)).collect();
    for bar in &bars {
        assert_eq!(bar.width, 160);
        assert_eq!(bar.height, 18, "Classic's caption height");
        assert_eq!(bar.bottom(), host.y + host.height - 10);
    }
    assert_eq!(bars[0].x, host.x + 2);
    assert_eq!(bars[1].x, host.x + 2 + 164);

    // Double-clicking an icon-title bar restores the window.
    let bar = bars[1];
    h.double_click(Point::new(bar.x + bar.width / 2, bar.y + bar.height / 2));
    assert_eq!(windows(&mut h)[1].state, MdiWindowState::Normal);
}

#[test]
fn ctrl_f4_closes_the_active_window() {
    let mut h = harness();
    h.focus_widget(h.app().docs[1].memo);
    let second = windows(&mut h)[1].id;
    h.send(Msg::SelectWindow(second));
    assert_eq!(windows(&mut h).len(), 4);
    h.press_key(
        Key::F(4),
        Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(windows(&mut h).len(), 3);
    assert_eq!(h.app().docs.len(), 3);
    assert_eq!(windows(&mut h)[0].title, "Untitled1");
    // The next window becomes active.
    assert!(windows(&mut h).iter().any(|window| window.active));
}

#[test]
fn window_menu_lists_children_with_a_check_and_more_windows() {
    let mut h = harness();
    let form = h.app().main;
    let window_items = |h: &mut Harness<Notebook>| {
        let menu = h.ui().menu_mut(form).expect("the form has a menu");
        let window = menu
            .items()
            .iter()
            .find(|item| item.caption() == "&Window")
            .and_then(|item| item.submenu())
            .expect("the Window submenu");
        window
            .items()
            .iter()
            .map(|item| (item.caption().to_owned(), item.is_checked()))
            .collect::<Vec<_>>()
    };
    let items = window_items(&mut h);
    for (index, (title, _)) in STARTER.iter().enumerate() {
        assert!(
            items
                .iter()
                .any(|(caption, _)| caption == &format!("{} {}", index + 1, title)),
            "the list numbers every child"
        );
    }
    assert!(
        items
            .iter()
            .any(|(caption, checked)| caption == "4 Untitled4" && *checked),
        "the active child is checked"
    );
    assert!(
        !items
            .iter()
            .any(|(caption, _)| caption.contains("More Windows"))
    );

    // Choosing an item activates it and moves the check.
    let third = windows(&mut h)[2].id;
    h.send(Msg::SelectWindow(third));
    let items = window_items(&mut h);
    assert!(
        items
            .iter()
            .any(|(caption, checked)| caption == "3 Untitled3" && *checked)
    );

    // Ten children: nine numbered entries and More Windows....
    for _ in 0..6 {
        h.send(Msg::New);
    }
    assert_eq!(windows(&mut h).len(), 10);
    let items = window_items(&mut h);
    assert!(items.iter().any(|(caption, _)| caption == "9 Untitled9"));
    assert!(
        items
            .iter()
            .any(|(caption, _)| caption == "&More Windows...")
    );
}

#[test]
fn child_captions_match_the_main_caption_in_every_theme() {
    let mut h = harness();
    h.send(Msg::Cascade);
    let first = windows(&mut h)[0].id;
    h.send(Msg::SelectWindow(first));
    let form = h.app().main;
    for theme in [ThemeChoice::Classic, ThemeChoice::Xp, ThemeChoice::Vista] {
        h.ui().set_theme(theme.build());
        h.send(Msg::Ignore);
        h.send(Msg::TileVertical);
        let first = windows(&mut h)[0].id;
        h.send(Msg::SelectWindow(first));
        let image = h.render();
        let outer = h.ui().form_rect(form).expect("the main form");
        let main_caption = image.pixel((outer.x + outer.width / 2) as u32, (outer.y + 4) as u32);
        let first = child_rect(&h, 0);
        let child_caption = image.pixel((first.x + first.width / 2) as u32, (first.y + 4) as u32);
        for channel in 0..3 {
            assert!(
                main_caption[channel].abs_diff(child_caption[channel]) <= 12,
                "{theme:?}: the active child's caption matches the main window's (channel {channel}): main {main_caption:?} child {child_caption:?} at {outer:?} {first:?}"
            );
        }
        // The inactive child's caption is visibly different.
        let second = child_rect(&h, 1);
        let inactive = image.pixel((second.x + second.width / 2) as u32, (second.y + 4) as u32);
        assert_ne!(
            (inactive[0], inactive[1], inactive[2]),
            (child_caption[0], child_caption[1], child_caption[2]),
            "{theme:?}: inactive captions differ from active ones"
        );
    }
}

#[test]
fn render_cascaded_in_every_theme() {
    let mut h = harness();
    h.ui().set_scheme(Scheme::windows_classic());
    h.send(Msg::Ignore);
    h.assert_snapshot("notebook_classic_cascaded");
    h.ui().set_theme(ThemeChoice::Xp.build());
    h.send(Msg::Ignore);
    h.assert_snapshot("notebook_xp_cascaded");
    h.ui().set_theme(ThemeChoice::Vista.build());
    h.send(Msg::Ignore);
    h.assert_snapshot("notebook_vista_cascaded");
}

#[test]
fn render_maximized_tiled_and_minimized() {
    let mut h = harness();
    h.ui().set_scheme(Scheme::windows_classic());
    h.send(Msg::Ignore);
    let id = windows(&mut h)[1].id;
    h.send(Msg::SelectWindow(id));
    let host = h.app().host;
    h.ui()
        .mdi_set_window_state(host, id, MdiWindowState::Maximized);
    h.send(Msg::Ignore);
    h.assert_snapshot("notebook_classic_maximized");

    h.ui().set_theme(ThemeChoice::Xp.build());
    h.send(Msg::Ignore);
    h.assert_snapshot("notebook_xp_maximized");

    h.ui().set_theme(ThemeChoice::Classic.build());
    h.ui()
        .mdi_set_window_state(host, id, MdiWindowState::Normal);
    h.send(Msg::TileVertical);
    h.assert_snapshot("notebook_classic_tiled_vertical");

    for index in 0..STARTER.len() {
        let id = windows(&mut h)[index].id;
        h.ui()
            .mdi_set_window_state(host, id, MdiWindowState::Minimized);
    }
    h.send(Msg::ArrangeIcons);
    h.assert_snapshot("notebook_classic_minimized");
}

#[test]
fn the_client_area_matches_the_requested_size() {
    let h = harness();
    let host = h.widget_rect(h.app().host).expect("the host");
    assert_eq!(host.width, CLIENT_SIZE.0 - 8);
    assert!(host.height > 300);
}

#[test]
fn edit_menu_uses_the_system_clipboard() {
    let mut h = harness();
    let id = active(&mut h);
    let memo = h.app().docs.iter().find(|doc| doc.id == id).unwrap().memo;
    h.focus_widget(memo);
    let text = h.ui()[memo].text().to_owned();
    h.ui()[memo].select(0, 4);
    h.send(Msg::Copy);
    assert_eq!(h.clipboard(), text.chars().take(4).collect::<String>());

    h.set_clipboard("PASTED");
    h.ui()[memo].select(0, 0);
    h.send(Msg::Paste);
    assert!(
        h.ui()[memo].text().starts_with("PASTED"),
        "paste goes through the widget"
    );

    h.ui()[memo].select(0, 6);
    h.send(Msg::Cut);
    assert_eq!(h.clipboard(), "PASTED");
    assert!(
        !h.ui()[memo].text().starts_with("PASTED"),
        "cut removes the selection"
    );
}
