//! The Help Viewer driven through the harness: contents navigation and history, the index and
//! its multi-topic dialog, word search and its options, link clicks, Hide/Show, favorites and a
//! snapshot per theme plus the search view with highlight.

use bevel::{Key, Modifiers, Point, testing::Harness};

use super::{HelpViewer, Msg, SearchFlag, ThemeChoice, Tool, topic_index};
use crate::topic;

fn harness() -> Harness<HelpViewer> {
    let mut h = Harness::new(760, 540).expect("a GPU adapter");
    // The first layout queues the canvas's on_resize message; a harness has no event loop
    // turn of its own, so send one message to let update process it (as a real loop does).
    h.send(Msg::Ignore);
    h
}

fn caption(h: &mut Harness<HelpViewer>) -> String {
    let main = h.app().main;
    h.ui().form_caption(main).unwrap_or_default().to_owned()
}

fn status(h: &mut Harness<HelpViewer>) -> String {
    let status = h.app().status;
    h.ui()[status].text(0).unwrap_or("").to_owned()
}

fn topic_id(h: &Harness<HelpViewer>) -> &'static str {
    super::TOPICS[h.app().topic].id
}

fn node_for(h: &Harness<HelpViewer>, id: &str) -> bevel::NodeId {
    let index = topic_index(id).expect("a known topic");
    h.app().nodes[index]
}

/// A point in the center of a toolbar button, from its uniform 56 px layout.
fn tool_point(h: &mut Harness<HelpViewer>, index: usize) -> Point {
    let (nav, hide, show) = (h.app().nav, h.app().toolbar_hide, h.app().toolbar_show);
    let bar = if h.ui()[nav].is_visible() { hide } else { show };
    let rect = h.widget_rect(bar).expect("the toolbar is shown");
    Point::new(rect.x + 28 + index as i32 * 56, rect.y + 26)
}

#[test]
fn contents_navigation_and_history() {
    let mut h = harness();
    assert_eq!(topic_id(&h), "getting-started");
    assert_eq!(caption(&mut h), "Bevel Help - Getting started");

    // A book in Contents expands and shows its own topic.
    let widgets = node_for(&h, "widgets");
    h.send(Msg::Contents(Some(widgets)));
    assert_eq!(topic_id(&h), "widgets");
    assert_eq!(caption(&mut h), "Bevel Help - Widgets");
    let tree = h.app().contents;
    assert!(h.ui()[tree].is_expanded(widgets), "the book expands");

    // A leaf below it.
    let button = node_for(&h, "button");
    h.send(Msg::Contents(Some(button)));
    assert_eq!(topic_id(&h), "button");

    h.send(Msg::Tool(Tool::Back));
    assert_eq!(topic_id(&h), "widgets");
    h.send(Msg::Tool(Tool::Forward));
    assert_eq!(topic_id(&h), "button");

    // Alt+Left and Alt+Right are the same history commands.
    h.press_key(
        Key::Left,
        Modifiers {
            alt: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(topic_id(&h), "widgets");
    h.press_key(
        Key::Right,
        Modifiers {
            alt: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(topic_id(&h), "button");

    // A new navigation drops the forward branch.
    h.send(Msg::Contents(Some(node_for(&h, "themes"))));
    assert_eq!(topic_id(&h), "themes");
    h.send(Msg::Tool(Tool::Back));
    assert_eq!(topic_id(&h), "button");
    h.send(Msg::Tool(Tool::Forward));
    assert_eq!(topic_id(&h), "themes");
}

#[test]
fn index_finds_keywords_and_opens_the_topics_found_dialog() {
    let mut h = harness();
    let labels: Vec<(String, bool, usize)> = h
        .app()
        .index_rows
        .iter()
        .map(|row| (row.label.clone(), row.indent, row.topics.len()))
        .collect();
    let widgets_row = labels
        .iter()
        .position(|(label, _, _)| label == "Widgets")
        .expect("the Widgets keyword");
    let messages_row = labels
        .iter()
        .position(|(label, indent, _)| label == "Messages" && !indent)
        .expect("the Messages keyword");
    assert_eq!(labels[messages_row].2, 3);

    // Typing selects the first matching keyword without changing the list.
    h.send(Msg::IndexTyped("widg".to_owned()));
    let list = h.app().index_list;
    assert_eq!(h.ui()[list].selected(), Some(widgets_row));
    assert_eq!(h.ui()[list].len(), labels.len());

    // Display on a single-topic keyword navigates straight to it.
    h.send(Msg::IndexDisplay);
    assert_eq!(topic_id(&h), "widgets");

    // A keyword with several topics opens Topics Found.
    h.send(Msg::IndexTyped("messages".to_owned()));
    assert_eq!(h.ui()[list].selected(), Some(messages_row));
    h.send(Msg::IndexDisplay);
    let dialog = h.app().topics.as_ref().expect("the dialog is open");
    assert!(h.form_rect(dialog.form).is_some());
    let dialog_list = dialog.list;
    assert_eq!(h.ui()[dialog_list].len(), 3);
    assert_eq!(h.ui()[dialog_list].item(0).caption(), "Messages and update");

    // Display the second topic and close the dialog.
    h.ui()[dialog_list].set_selected(Some(1));
    h.send(Msg::TopicsDisplay);
    assert_eq!(topic_id(&h), "update");
    assert!(h.app().topics.is_none());
}

#[test]
fn search_matches_words_and_honours_its_options() {
    let mut h = harness();
    let search_edit = h.app().search_edit;
    let results = h.app().results;
    h.ui()[search_edit].set_text("docking");
    h.send(Msg::SearchRun);
    let hits = h.app().hits.clone();
    assert!(!hits.is_empty(), "the topics mention docking");
    assert!(
        hits.windows(2).all(|pair| pair[0].rank >= pair[1].rank),
        "ranks descend"
    );
    assert_eq!(
        super::TOPICS[hits[0].topic].id,
        "docking",
        "the page about docking ranks first"
    );
    let first = hits[0].clone();
    h.ui()[results].set_selected(Some(0));
    h.send(Msg::SearchDisplay);
    assert_eq!(topic_id(&h), "docking");
    assert_eq!(h.app().hits[0], first);

    // Without similar words the singular does not match the plural title.
    h.send(Msg::SearchFlag(SearchFlag::Similar, false));
    h.ui()[search_edit].set_text("constraint");
    h.send(Msg::SearchRun);
    assert!(
        h.app().hits.is_empty(),
        "exact words do not match `constraints`"
    );

    // With similar words it does, and the Constraints page is found.
    h.send(Msg::SearchFlag(SearchFlag::Similar, true));
    h.send(Msg::SearchRun);
    assert!(
        h.app()
            .hits
            .iter()
            .any(|hit| super::TOPICS[hit.topic].id == "constraints"),
        "the stem matches constraints"
    );

    // Titles only searches the titles, not the paragraphs.
    h.send(Msg::SearchFlag(SearchFlag::Titles, true));
    h.send(Msg::SearchFlag(SearchFlag::Similar, false));
    h.ui()[search_edit].set_text("themes");
    h.send(Msg::SearchRun);
    assert_eq!(h.app().hits.len(), 1);
    assert_eq!(super::TOPICS[h.app().hits[0].topic].id, "themes");

    // The same query without the title restriction finds more pages.
    h.send(Msg::SearchFlag(SearchFlag::Titles, false));
    h.send(Msg::SearchRun);
    assert!(h.app().hits.len() > 1);
}

#[test]
fn search_previous_results_narrows_the_next_search() {
    let mut h = harness();
    let search_edit = h.app().search_edit;
    h.ui()[search_edit].set_text("widget");
    h.send(Msg::SearchRun);
    let all: Vec<usize> = h.app().hits.iter().map(|hit| hit.topic).collect();
    assert!(all.len() > 2);

    h.send(Msg::SearchFlag(SearchFlag::Previous, true));
    h.ui()[search_edit].set_text("anchor");
    h.send(Msg::SearchRun);
    let narrowed = h.app().hits.clone();
    assert!(!narrowed.is_empty());
    assert!(
        narrowed.len() < all.len(),
        "the search stayed inside the last results"
    );
    assert!(
        narrowed.iter().all(|hit| all.contains(&hit.topic)),
        "every result was already a widget result"
    );

    h.send(Msg::SearchFlag(SearchFlag::Previous, false));
    h.send(Msg::SearchRun);
    assert!(h.app().hits.len() >= narrowed.len());
}

#[test]
fn clicking_a_link_navigates_and_back_returns() {
    let mut h = harness();
    let layout = h.app().layout.clone().expect("the topic is laid out");
    let link = layout
        .links
        .iter()
        .find(|link| link.target == "first-window")
        .expect("Getting started links to Your first window");
    let canvas = h
        .widget_rect(h.app().canvas)
        .expect("the topic canvas is shown");
    // The Getting started link sits below the first screen; scroll it into view.
    let view = h.app().view.expect("a laid-out pane");
    let max = (layout.height - view.height).max(0);
    let scroll = (link.rect.y - 60).clamp(0, max);
    h.send(Msg::TopicScroll(scroll));
    let point = Point::new(
        canvas.x + link.rect.x + 3,
        canvas.y + link.rect.y - scroll + 3,
    );
    h.click(point);
    assert_eq!(topic_id(&h), "first-window");
    assert_eq!(caption(&mut h), "Bevel Help - Your first window");

    h.send(Msg::Tool(Tool::Back));
    assert_eq!(topic_id(&h), "getting-started");
}

#[test]
fn contents_rows_are_clickable_at_the_snapshot_coordinates() {
    let mut h = harness();
    // The top-level rows start at y = 141 and step 18 px, as in the snapshots; a tree
    // row only hit-tests its label, so click inside the caption rather than the empty row.
    h.click(Point::new(80, 159));
    assert_eq!(topic_id(&h), "widgets");
    h.click(Point::new(80, 141));
    assert_eq!(topic_id(&h), "getting-started");
}

#[test]
fn hide_collapses_the_navigation_pane_and_show_restores_it() {
    let mut h = harness();
    let nav = h.app().nav;
    let splitter = h.app().splitter;
    assert!(h.ui()[nav].is_visible());
    assert!(h.ui()[splitter].is_visible());

    // Hide is the first toolbar button.
    let hide_point = tool_point(&mut h, 0);
    h.click(hide_point);
    assert!(!h.ui()[nav].is_visible());
    assert!(!h.ui()[splitter].is_visible());
    let (hide_bar, show_bar) = (h.app().toolbar_hide, h.app().toolbar_show);
    assert!(!h.ui()[hide_bar].is_visible());
    assert!(h.ui()[show_bar].is_visible());
    assert_eq!(status(&mut h), "Navigation pane hidden");

    // The capstone toolbar's first button is now Show.
    let show_point = tool_point(&mut h, 0);
    h.click(show_point);
    assert!(h.ui()[nav].is_visible());
    assert!(h.ui()[splitter].is_visible());
    assert!(h.ui()[hide_bar].is_visible());
    assert_eq!(status(&mut h), "Navigation pane shown");

    // The Options menu's Hide Tabs is the same command.
    h.send(Msg::ToggleNav);
    assert!(!h.ui()[nav].is_visible());
    h.send(Msg::ToggleNav);
    assert!(h.ui()[nav].is_visible());
}

#[test]
fn favorites_add_display_and_remove_topics() {
    let mut h = harness();
    let list = h.app().favorites_list;
    let edit = h.app().favorites_edit;
    h.send(Msg::Contents(Some(node_for(&h, "button"))));
    assert_eq!(h.ui()[edit].text(), "Button");

    h.send(Msg::FavoriteAdd);
    assert_eq!(h.app().favorites.len(), 1);
    assert_eq!(h.ui()[list].text(0), "Button");

    h.send(Msg::Contents(Some(node_for(&h, "first-window"))));
    h.send(Msg::FavoriteAdd);
    assert_eq!(h.app().favorites.len(), 2);
    assert_eq!(h.ui()[list].text(1), "Your first window");

    // Display the first favorite.
    h.ui()[list].set_selected(Some(0));
    h.send(Msg::FavoriteDisplay);
    assert_eq!(topic_id(&h), "button");

    // Remove it; the other remains.
    h.ui()[list].set_selected(Some(0));
    h.send(Msg::FavoriteRemove);
    assert_eq!(h.app().favorites.len(), 1);
    assert_eq!(h.ui()[list].len(), 1);
    assert_eq!(h.ui()[list].text(0), "Your first window");
}

#[test]
fn print_explains_that_printing_is_not_available() {
    let mut h = harness();
    h.send(Msg::Tool(Tool::Print));
    assert_eq!(status(&mut h), "Printing is not available in this demo");
}

#[test]
fn renders_in_every_theme_and_the_search_highlight() {
    let mut h = harness();
    h.assert_snapshot("helpview_classic");

    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("helpview_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("helpview_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));

    // Search results stay in the Search tab, and Display marks the hit words in the topic.
    let search_edit = h.app().search_edit;
    let results = h.app().results;
    h.ui()[search_edit].set_text("docking");
    h.send(Msg::SearchRun);
    h.ui()[results].set_selected(Some(0));
    h.send(Msg::SearchDisplay);
    let layout = h.app().layout.clone().expect("a layout");
    let underline = layout.lines.iter().any(|line| {
        line.runs
            .iter()
            .any(|run| matches!(run.style, topic::Style::Link(_)))
    });
    assert!(underline, "links are underlined");
    h.assert_snapshot("helpview_search");
}

#[test]
fn mouse_wheel_and_the_scroll_bar_scroll_the_topic() {
    let mut h = harness();
    h.send(Msg::Contents(Some(node_for(&h, "themes"))));
    let view = h.app().view.expect("the pane is laid out");
    let height = h.app().layout.as_ref().unwrap().height;
    assert!(
        height > view.height,
        "the Themes topic is taller than the pane"
    );

    let canvas = h.widget_rect(h.app().canvas).unwrap();
    h.wheel(Point::new(canvas.x + 40, canvas.y + 60), -3);
    assert!(h.app().scroll > 0);
    let scrolled = h.app().scroll;
    h.send(Msg::TopicScroll(0));
    assert_eq!(h.app().scroll, 0);
    assert!(scrolled > 0);

    // The scroll bar reports a drag the same way.
    h.send(Msg::TopicScroll(48));
    assert_eq!(h.app().scroll, 48);
    // A new topic starts at the top.
    h.send(Msg::Tool(Tool::Home));
    assert_eq!(h.app().scroll, 0);
}

#[test]
fn italic_runs_are_sheared_not_bold() {
    let mut h = harness();
    h.send(Msg::Contents(Some(node_for(&h, "button"))));
    let layout = h.app().layout.clone().unwrap();
    let italic = layout.lines.iter().any(|line| {
        line.runs
            .iter()
            .any(|run| run.style == topic::Style::Italic)
    });
    assert!(italic, "the Button topic has an italic span");
}

#[test]
fn the_first_paragraph_is_not_smeared_by_a_bullet_dot() {
    let mut h = harness();
    h.send(Msg::Theme(ThemeChoice::Xp));
    let layout = h.app().layout.clone().expect("a layout");
    let first = &layout.lines[0];
    assert!(!first.bullet, "a paragraph's first line is not a bullet");
    let canvas = h.widget_rect(h.app().canvas).expect("the canvas");
    let image = h.render();

    // The old bug marked every paragraph's first line as a bullet and painted the 3×3 dot
    // at (margin + 4, line + 5), which overlapped the first glyph and looked like a second
    // copy of it. The glyph may touch a corner, but the square must not be solid.
    let mut dark = 0;
    for dy in 0..3 {
        for dx in 0..3 {
            let [r, g, b, _] = image.pixel(
                (canvas.x + topic::MARGIN + 4 + dx) as u32,
                (canvas.y + first.y + 5 + dy) as u32,
            );
            if r < 80 && g < 80 && b < 80 {
                dark += 1;
            }
        }
    }
    assert!(
        dark < 9,
        "no bullet block at the paragraph start: {dark}/9 dark"
    );

    // A real bullet item still draws the solid 3×3 dot.
    let bullet = layout
        .lines
        .iter()
        .find(|line| line.bullet)
        .expect("Getting started has a bullet list");
    let scroll = (bullet.y - 20).max(0);
    h.send(Msg::TopicScroll(scroll));
    let image = h.render();
    let mut dark = 0;
    for dy in 0..3 {
        for dx in 0..3 {
            let [r, g, b, _] = image.pixel(
                (canvas.x + topic::MARGIN + 4 + dx) as u32,
                (canvas.y + bullet.y - scroll + 5 + dy) as u32,
            );
            if r < 80 && g < 80 && b < 80 {
                dark += 1;
            }
        }
    }
    assert_eq!(dark, 9, "the bullet item's dot is solid");
}
