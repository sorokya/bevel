# Bevel Mail

An original 2002-era three-pane e-mail and news client built from bevel's widgets. The
layout follows the desktop mail clients of 2001–2002 (Outlook Express 6, Netscape 7 and
Eudora 5 share the shape): a large-button toolbar with text under the glyphs, a folder tree
over a contacts pane, a sortable report-list of messages and a header band over the preview.
The name, glyphs, contacts and 26 sample messages are invented for this demo; no product
name, icon, bitmap or logo is copied.

```sh
cargo run -p mail
cargo run -p mail -- --theme=xp
```

## What it shows

- **The window**: File, Edit, View, Tools, Message and Help menus; a flat toolbar of 24×24
  original glyphs with captions underneath (Create Mail, Reply, Reply All, Forward, Print,
  Delete, Send/Recv, Addresses, Find). Create Mail, Send/Recv and Find carry drop-down
  arrows; the mail commands enable and disable with the selection.
- **Layout**: an "Inbox – 7 unread" folder bar in a blue gradient strip, a folder tree with
  bold unread counts (Local Folders → Inbox (7), Outbox, Sent Items, Deleted Items,
  Drafts (2), plus the `bevel.public` news account and two groups), a Contacts pane under the
  tree and splitters between all three panes.
- **Message list**: priority, attachment and flag columns, From, Subject and Received with
  sort arrows, bold unread rows with a closed envelope and plain read rows with an open one.
  News groups show threads with a `+`/`-` before the root subject; double-clicking the root
  collapses or expands the replies.
- **Preview**: the From/To/Subject band on a light-grey strip over a read-only, word-wrapped
  `Memo`. Selecting an unread message arms a 5-second read timer; when it fires the row turns
  plain, the envelope opens, and the tree, folder bar and status bar counts drop.
- **Compose**: a separate "New Message" form with its own Send/Cut/Copy/Paste/Undo/Check/
  Spelling/Attach/Priority toolbar, To/Cc/Subject fields with address-book buttons, a
  text-only formatting bar and a body `Memo`. Reply and Reply All prefill the recipient and
  quote the original with `>` lines; Send puts the message in the Outbox.
- **Send and Receive**: a "Tasks" dialog with a progress bar, a "Hang up when finished"
  check box and a Details >> task list, driven by a timer. It moves the Outbox to Sent Items
  at 100% and closes itself.
- **Dialogs**: Find Message (From, Sent to, Subject, Message, and Received after/before
  `DateTimePicker`s), the Address Book (a report `ListView` of six contacts with a Properties
  form) and Tools → Options (eight tabs: General, Read, Send, Compose, Signatures, Security,
  Connection, Maintenance; the first two are populated and the rest are placeholders).
- **Sample data**: 26 original messages about a fictional bevel project, three attachments,
  several flags and high-priority rows, and six contacts.

## Keys

| Key | Action |
|---|---|
| Ctrl+N | New Message |
| F5 | Send and Receive |
| Ctrl+F | Find Message |
| Ctrl+R / Ctrl+E | Reply / Reply All |
| Ctrl+D | Delete the selected message |
| Ctrl+Shift+T | Cycle Classic → XP → Vista (for tests and the browser build) |

## Measurements

The window is 900×600 at 96 DPI. The large toolbar uses 24×24 glyphs with a 3 px top gap, the
caption 1 px below and 3 px under it, so each cell is about 44 px tall; this is the
`ToolBar`'s existing caption layout, extended so a large image list grows the row instead of
the fixed 16 px. The folder bar is 20 px; the list's report rows are the theme's 17 px; the
preview band is 58 px (three 18 px lines starting at 6); the status bar is the theme's 20 px.
The message columns are 22/20/20/20/140/300/110 px. The compose window is 620×500. The
Send/Receive dialog is 400×300. The Options dialog is 480×440. These are derived from the
common 2001–2002 client layout, not a lossless capture; the exact art, type and wording are
original.

## Fonts and themes

bevel is MIT and ships no font data. The example enables `theme-xp` and `theme-vista` and
loads the strikes from `crates/bevel-fonts/fonts/`: `bevel-xp-sans.bvf`, `bevel-ui-sans.bvf`,
`bevel-vista-sans.bvf` and `bevel-caption-sans.bvf`. Native builds search `$BEVEL_FONTS`, the
current directory's `crates/bevel-fonts/fonts/`, the workspace's `crates/bevel-fonts/fonts/` and the executable's
`crates/bevel-fonts/fonts`/`fonts`; the browser embeds the same strikes. A missing family falls back to
the embedded face. **Distribution:** shipping the app means shipping the strikes' licences
(Apache-2.0 for the XP face, OFL-1.1 for the UI, Vista and caption faces); see
`assets/fonts/README.md`.

`View → Theme` switches Classic, XP Luna and Vista at run time, or start with
`cargo run -p mail -- --theme=classic` (also `xp`, `vista`), `BEVEL_MAIL_THEME=vista`, or
`?theme=xp` in the browser.

## Fixed clock

The sample messages, the read timer and the send time use a fixed clock (14 December 2026,
09:30) so the list and snapshots are deterministic. Nothing reads the system time.

## Tests

`cargo test -p mail` drives the demo through the harness:

- folder selection filtering the list and updating the folder bar;
- sorting by Subject (twice, for both directions) and by priority;
- the 5-second read timer marking a message read and updating the tree, title and status;
- Reply prefilling To/Subject and quoting the body;
- Send → Outbox → Send/Recv → Sent Items through the progress dialog;
- Delete moving a message to Deleted Items;
- Find narrowing the results and New Search restoring the folder;
- the news thread collapsing and expanding;
- the Options page count;
- Classic/XP/Vista main-window snapshots, Compose in Classic and XP, Send/Recv with Details
  expanded and Options in Classic.

`tests/web/mail.spec.ts` takes the Classic and XP browser snapshots.

## Known gaps

The body is plain text (`Memo`), so the formatting bar's toggles are presentational; the
demo has no rich-text model. Cut/Copy/Paste are inert, and the compose To/Cc address-book
buttons are presentational (the main Address Book dialog is real). bevel has no
widget-to-form resize request, so the Send/Recv dialog keeps its full height when Details is
hidden. The news threads are flattened rows rebuilt by the app rather than an in-list `+`/`-`
cell; Windows' report view has no subitem expander.
