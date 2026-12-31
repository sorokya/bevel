//! The mail client driven through the harness: folders and the folder bar, sorting, the read
//! timer, reply quoting, Send → Outbox → Send/Recv → Sent Items, Delete, Find and the news
//! threads, plus the required snapshots.

use std::time::Duration;

use bevel::testing::Harness;

use crate::{Mail, Msg, ThemeChoice, data::Folder};

fn harness() -> Harness<Mail> {
    let mut h = Harness::new(920, 620).expect("a GPU adapter");
    h.send(Msg::Ignore);
    h
}

fn select_folder(h: &mut Harness<Mail>, key: &str) {
    let tree = h.app().tree;
    let node = h.ui()[tree].find(key);
    h.send(Msg::FolderSelected(node));
}

fn select_row(h: &mut Harness<Mail>, row: usize) {
    let list = h.app().list;
    h.ui()[list].set_selected(Some(row));
    h.send(Msg::ListSelected(Some(row)));
}

fn ticks(h: &mut Harness<Mail>, count: usize) {
    for _ in 0..count {
        h.run_timers_after(Duration::from_millis(100));
    }
}

fn folder_count(h: &Harness<Mail>, folder: Folder) -> usize {
    h.app()
        .messages
        .iter()
        .filter(|message| message.folder == folder)
        .count()
}

#[test]
fn folder_selection_filters_the_list_and_updates_the_title() {
    let mut h = harness();
    assert_eq!(h.app().folder, Folder::Inbox);
    assert_eq!(h.app().visible.len(), 12);
    assert!(h.app().title_text.starts_with("Inbox"));

    select_folder(&mut h, "sent");
    assert_eq!(h.app().folder, Folder::Sent);
    assert_eq!(h.app().visible.len(), folder_count(&h, Folder::Sent));
    assert!(h.app().title_text.starts_with("Sent Items"));

    select_folder(&mut h, "drafts");
    assert_eq!(h.app().folder, Folder::Drafts);
    assert_eq!(h.app().visible.len(), 2);
    assert!(h.app().title_text.starts_with("Drafts"));

    select_folder(&mut h, "inbox");
    assert_eq!(h.app().visible.len(), 12);
    assert!(h.app().title_text.starts_with("Inbox"));
}

#[test]
fn clicking_a_column_sorts_the_visible_rows() {
    let mut h = harness();
    select_folder(&mut h, "inbox");
    // Received, newest first, is the default.
    assert_eq!(h.app().sort, (6, false));

    h.send(Msg::SortColumn(5));
    assert_eq!(h.app().sort, (5, true));
    let subjects: Vec<String> = h
        .app()
        .visible
        .iter()
        .map(|&id| h.app().messages[id].subject.to_lowercase())
        .collect();
    let mut sorted = subjects.clone();
    sorted.sort();
    assert_eq!(
        subjects, sorted,
        "Subject sorts ascending on the first click"
    );

    h.send(Msg::SortColumn(5));
    assert_eq!(h.app().sort, (5, false));
    let subjects: Vec<String> = h
        .app()
        .visible
        .iter()
        .map(|&id| h.app().messages[id].subject.to_lowercase())
        .collect();
    let mut reversed = subjects.clone();
    reversed.sort();
    reversed.reverse();
    assert_eq!(subjects, reversed, "the second click reverses the order");

    h.send(Msg::SortColumn(1));
    assert_eq!(h.app().sort, (1, false));
    assert_eq!(
        h.app().messages[h.app().visible[0]].priority,
        crate::data::Priority::High,
        "high priority sorts first"
    );
}

#[test]
fn the_read_timer_marks_a_message_read_and_updates_the_counts() {
    let mut h = harness();
    select_folder(&mut h, "inbox");
    select_row(&mut h, 0);
    let id = h.app().selected_id.expect("a selected message");
    assert!(h.app().messages[id].unread);
    assert!(h.app().read_timer.is_some(), "the read timer is armed");
    assert!(h.app().title_text.contains("unread"));

    let tree = h.app().tree;
    let inbox = h.ui()[tree].find("inbox").expect("the Inbox node");
    assert_eq!(h.ui()[tree].caption(inbox), Some("Inbox (7)"));

    h.run_timers_after(Duration::from_secs(6));
    assert!(!h.app().messages[id].unread);
    assert!(h.app().read_timer.is_none());
    assert_eq!(h.ui()[tree].caption(inbox), Some("Inbox (6)"));
    assert!(h.app().title_text.contains("6 unread"));

    // The list rebuilt with the same message selected.
    assert_eq!(h.app().selected_id, Some(id));
}

#[test]
fn reply_prefills_the_recipient_and_quotes_the_body() {
    let mut h = harness();
    select_folder(&mut h, "inbox");
    select_row(&mut h, 0);
    let original = h.app().messages[h.app().selected_id.unwrap()].clone();
    h.send(Msg::Reply);

    let compose = h.app().compose.as_ref().expect("the compose window");
    let (to, subject, body_handle, form) =
        (compose.to, compose.subject, compose.body, compose.form);
    assert_eq!(h.ui()[to].text(), original.from_addr);
    let expected = format!("Re: {}", original.subject);
    assert_eq!(h.ui()[subject].text(), expected);
    assert_eq!(
        h.ui().form_caption(form),
        Some(expected.as_str()),
        "the window title is the subject"
    );
    let body = h.ui()[body_handle].text().to_owned();
    assert!(body.contains("----- Original Message -----"));
    assert!(body.contains("> Hi Alex,"), "the body is quoted: {body}");
}

#[test]
fn a_new_message_takes_its_title_from_the_subject() {
    let mut h = harness();
    h.send(Msg::NewMessage);
    let form = h.app().compose.as_ref().expect("the compose window").form;
    assert_eq!(h.ui().form_caption(form), Some("New Message"));
    h.send(Msg::ComposeSubject("M6 toolbar notes".to_owned()));
    assert_eq!(h.ui().form_caption(form), Some("M6 toolbar notes"));
    h.send(Msg::ComposeSubject(String::new()));
    assert_eq!(h.ui().form_caption(form), Some("New Message"));
}

#[test]
fn the_received_column_fits_a_bold_date_and_keeps_the_sort_arrow() {
    let mut h = harness();
    let list = h.app().list;
    let (width, bold, columns) = {
        let ui = h.ui();
        (
            ui[list].columns()[6].get_width(),
            ui.text_size("14/12/2026 09:12", true).width,
            ui[list].columns().len(),
        )
    };
    assert_eq!(columns, 7);
    assert!(
        width >= bold + 16,
        "the bold date and the sort arrow fit: {width} >= {bold} + 16"
    );
    assert!(h.ui()[list].columns()[5].get_width() > 200);
}

#[test]
fn send_moves_the_message_to_sent_items_through_the_progress_dialog() {
    let mut h = harness();
    h.send(Msg::NewMessage);
    let compose = h.app().compose.as_ref().expect("the compose window");
    let (to, subject, body) = (compose.to, compose.subject, compose.body);
    h.ui()[to].set_text("priya@bevel.example");
    h.ui()[subject].set_text("M6 toolbar notes");
    h.ui()[body].set_text("Priya,\n\nHere are the toolbar measurements.\n\nAlex");
    h.send(Msg::ComposeSend);

    assert!(h.app().compose.is_none(), "Send closes the compose window");
    assert_eq!(folder_count(&h, Folder::Outbox), 1);
    let sent_before = folder_count(&h, Folder::Sent);

    h.send(Msg::SendRecv);
    assert!(h.app().sendrecv.is_some(), "the progress dialog opens");
    ticks(&mut h, 4);
    assert!(h.app().sendrecv.is_some(), "progress is still running");
    ticks(&mut h, 8);
    assert!(h.app().sendrecv.is_none(), "the dialog closes when done");
    assert_eq!(folder_count(&h, Folder::Outbox), 0);
    assert_eq!(folder_count(&h, Folder::Sent), sent_before + 1);
    let sent = h
        .app()
        .messages
        .iter()
        .find(|message| message.subject == "M6 toolbar notes")
        .expect("the sent message");
    assert_eq!(sent.folder, Folder::Sent);
}

#[test]
fn delete_moves_the_selected_message_to_deleted_items() {
    let mut h = harness();
    select_folder(&mut h, "inbox");
    select_row(&mut h, 1);
    let id = h.app().selected_id.expect("a selected message");
    let deleted_before = folder_count(&h, Folder::Deleted);
    h.send(Msg::Delete);
    assert_eq!(h.app().messages[id].folder, Folder::Deleted);
    assert_eq!(folder_count(&h, Folder::Deleted), deleted_before + 1);
    assert_eq!(h.app().visible.len(), 11);
    assert!(h.app().title_text.starts_with("Inbox"));
}

#[test]
fn find_narrows_the_results_and_new_search_restores_the_folder() {
    let mut h = harness();
    h.send(Msg::Find);
    let find = h.app().find.as_ref().expect("the Find Message dialog");
    let (subject, form) = (find.subject, find.form);
    h.ui()[subject].set_text("atlas");
    h.send(Msg::FindNow);
    assert!(!h.ui().has_popup(), "the dialog stays a normal form");
    assert!(h.app().filter.is_some());
    assert!(!h.app().visible.is_empty());
    assert!(h.app().visible.len() < h.app().messages.len());
    for &id in &h.app().visible {
        assert!(
            h.app().messages[id]
                .subject
                .to_lowercase()
                .contains("atlas")
        );
    }
    assert!(h.app().title_text.starts_with("Find Results"));

    h.send(Msg::FindNewSearch);
    assert!(h.app().filter.is_none());
    assert_eq!(h.app().visible.len(), 12);
    assert!(h.app().title_text.starts_with("Inbox"));
    h.send(Msg::FindClose);
    h.render();
    assert!(h.form_rect(form).is_none(), "the Find dialog closes");
}

#[test]
fn news_groups_collapse_and_expand_a_thread() {
    let mut h = harness();
    select_folder(&mut h, "news-general");
    assert_eq!(h.app().visible.len(), 2);
    h.send(Msg::ListActivated(0));
    assert_eq!(h.app().visible.len(), 1, "the reply is hidden");
    h.send(Msg::ListActivated(0));
    assert_eq!(h.app().visible.len(), 2, "the reply comes back");
}

#[test]
fn the_options_dialog_has_eight_tabs() {
    let mut h = harness();
    h.send(Msg::Options);
    let pages = h.app().options.as_ref().expect("the Options dialog").pages;
    assert_eq!(h.ui()[pages].page_count(), 8);
    assert_eq!(h.ui()[pages].selected_index(), 0);
    h.ui()[pages].set_selected_index(1);
    assert_eq!(h.ui()[pages].selected_index(), 1);
}

#[test]
fn renders_the_main_window_in_every_theme() {
    let mut h = harness();
    h.assert_snapshot("mail_main_classic");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("mail_main_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("mail_main_vista");
}

#[test]
fn renders_the_compose_window_in_classic_and_xp() {
    let mut h = harness();
    select_folder(&mut h, "inbox");
    select_row(&mut h, 0);
    h.send(Msg::Reply);
    assert!(h.app().compose.is_some());
    h.assert_snapshot("mail_compose_classic");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("mail_compose_xp");
}

#[test]
fn renders_send_and_receive_with_details_expanded() {
    let mut h = harness();
    h.send(Msg::SendRecv);
    h.send(Msg::SendRecvDetails);
    ticks(&mut h, 6);
    assert!(h.app().sendrecv.as_ref().is_some_and(|d| d.details_shown));
    h.assert_snapshot("mail_progress_classic");
}

#[test]
fn renders_options_in_classic() {
    let mut h = harness();
    h.send(Msg::Options);
    assert!(h.app().options.is_some());
    h.assert_snapshot("mail_options_classic");
}
