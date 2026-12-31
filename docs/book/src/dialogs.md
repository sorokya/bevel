# Dialogs and common dialogs

A dialog is an ordinary form with a dialog border, made modal to its owner, usually centered
on the screen. Its buttons carry a `ModalResult`; when one is clicked the form closes and its
owner gets the result. bevel also provides the standard message box and the Win32-style
common dialogs (file, folder, find/replace, colour and font).

## A custom modal dialog

```rust,ignore
fn show_options(ui: &mut Ui<Msg>, owner: FormId) -> FormId {
    let mut form = ui
        .form()
        .caption("Options")
        .size(320, 180)
        .border(BorderStyle::Dialog)
        .modal(owner)
        .centered()
        .on_result(Msg::OptionsClosed);
    let body = form.add(Panel::new().align(Align::Client));
    form.add_to(body, CheckBox::new("&Show hidden files").bounds(12, 12, 240, 17));
    form.add_to(
        body,
        Button::new("OK")
            .modal_result(ModalResult::Ok)
            .bounds(150, 140, 75, 23),
    );
    form.add_to(
        body,
        Button::new("Cancel")
            .cancel(true)
            .modal_result(ModalResult::Cancel)
            .bounds(232, 140, 75, 23),
    );
    form.id()
}
```

- `border(BorderStyle::Dialog)` gives the fixed-size dialog frame; use
  `BorderStyle::ResizableDialog` for a resizable one.
- `modal(owner)` blocks input to the owner (and closes its menus and popups).
- `centered()` centers it on the screen.
- `on_result(message)` receives the `ModalResult` that closed the form. The close button and
  Esc give `Cancel` unless the form set a different `close_result`.
- `Button::modal_result` closes the nearest modal form with that result. `.cancel(true)` makes
  Esc press the button; `.default(true)` makes Enter press it.

A modeless dialog is just a form without `.modal`; keep its `FormId` to close it with
`Ui::close`.

## Message boxes

`Ui::message_dialog` sizes itself to its text, centers on the screen and takes no input to its
owner until it closes:

```rust,ignore
ui.message_dialog(
    self.main,
    "Save changes before closing?",
    "Editor",
    MessageIcon::Question,
    MessageButtons::YesNoCancel,
    Msg::SaveAnswer,
);
```

The message closure receives the chosen `ModalResult`. `MessageIcon` is `None`, `Error`,
`Warning`, `Information` or `Question`; `MessageButtons` is `Ok`, `OkCancel`,
`AbortRetryIgnore`, `YesNoCancel`, `YesNo` or `RetryCancel`. `MessageButtons::cancel` says
what Esc gives.

## File dialogs

`FileDialog` implements the Win32 open/save dialog with a `PlacesBar`, a file list, a name
field, filters and a view switch. The app supplies a `FileSystem`; `StdFileSystem` uses the
real disk, and `MemoryFileSystem` backs the examples and tests.

```rust,ignore
use bevel::{FileDialog, FileDialogOptions, FileDialogResult, FileFilter, FileView, StdFileSystem};

let options = FileDialogOptions::new()
    .caption("Open")
    .initial_dir("/Documents")
    .initial_name("notes.txt")
    .view(FileView::List)
    .filters([
        FileFilter::new("Text Documents (*.txt)", ["*.txt"]),
        FileFilter::new("All Files (*.*)", ["*.*"]),
    ]);
self.file = Some(FileDialog::open(
    ui,
    self.main,
    options,
    Box::new(StdFileSystem::new()),
    Msg::FileDialog,
    Msg::FileResult,
));

// Later:
match result {
    FileDialogResult::Open { path, .. } => self.open(ui, &path),
    FileDialogResult::Save { path, .. } => self.save(ui, &path),
    FileDialogResult::Cancelled => {}
    FileDialogResult::Failed { message } => self.status(ui, &message),
}
```

`FileDialog::save` takes the same arguments. The dialog stays alive while the user navigates:
feed its own messages back by keeping the `FileDialog` value (as the gallery does) and close
it when the result arrives.

### System file pickers

With the optional `native-dialogs` feature, `FileDialog` and `FolderDialog` use the system's
own picker when one is available: the Windows common item dialog, macOS
`NSOpenPanel`/`NSSavePanel`, and the XDG desktop portal on Linux (never GTK). The same
`FileDialogOptions`, `FileFilter`, `FolderDialogOptions`, `FileDialogResult` and
`FolderDialogResult` types are used. The picker belongs to the owner window, is modal to it,
and runs in a bevel task so the window keeps painting and answering the compositor. On macOS
the panel is created on the main thread as rfd requires.

Titles, start folders, suggested names and filters carry over; `*.ext` patterns become
extension filters and `*.*` becomes the all-files filter. If the system has no picker (no
portal running on Linux), on the web, or on a build without the feature, the call falls back
to bevel's own dialog as before. A second request while one is open is ignored, and an
answer for a closed form is ignored. If the system picker returns cancelled within 300 ms of
opening (as when it could not open), bevel opens its own dialog instead; on Linux it also
treats the portal as unavailable and skips the system picker for the rest of the session.

`FileDialogResult::Failed { message }` and `FolderDialogResult::Failed { message }` are
separate from `Cancelled` and show a clear message box for errors such as a chosen path
that is not valid UTF-8. rfd reports a failed system dialog the same as cancel, so cancel
and system failure share `Cancelled`. Save asks before overwriting when the system does;
if the platform did not add a missing filter extension, bevel adds it as before and asks
before overwriting that resulting name.

`FileDialog::form()` returns `Option<FormId>` (it is `None` for a system picker). Tests never
open real system pickers: install `bevel::testing::FakePicker` with `Ui::set_native_picker`
(or `Harness::set_native_picker`) to record requests and answer them. The gallery example
enables the feature.

## Folder picker

`FolderDialog` is the Browse for Folder common dialog. It has the same resizable dialog frame,
places bar, folder-tree Look in drop-down and report list as the file dialog, but lists
folders only and chooses a folder. It uses the same `FileSystem` providers: `StdFileSystem`
is the real disk on desktop, and `MemoryFileSystem` or an app-provided virtual provider backs
it on the web too. (As with `FileDialog`, `StdFileSystem` is unavailable on WASM; pass a
virtual provider there.)

```rust,ignore
use bevel::{FolderDialog, FolderDialogAction, FolderDialogOptions, FolderDialogResult};

let options = FolderDialogOptions::new()
    .caption("Browse for Folder")
    .initial_dir("/Documents")
    .view(FileView::List);
self.folder = Some(FolderDialog::browse(
    ui,
    self.main,
    options,
    Box::new(self.fs.clone()),
    Msg::FolderDialog,
    Msg::FolderResult,
));

// Later:
match result {
    FolderDialogResult::Folder { path } => self.set_project_folder(ui, &path),
    FolderDialogResult::Cancelled => {}
    FolderDialogResult::Failed { message } => self.status(ui, &message),
}
```

`FolderDialogAction` mirrors the file dialog's actions (`Select`, `Activate`, `Up`,
`NewFolder`, `View`, `Place`, `LookIn`, `Accept`, `Cancel`, `Noop`). Accepting returns the
selected folder, or the current folder when no row is selected.

## Find and replace

`Ui::find_dialog` and `Ui::replace_dialog` show the modeless Win32 dialogs. They are driven
from the app's messages and return a `FindRequest` when the user asks to search:

```rust,ignore
let options = FindDialogOptions::new()
    .find_what("")
    .match_case(false)
    .show_whole_word(true);
self.find = Some(ui.find_dialog(self.main, options, Msg::Find));

// In update:
if let Some(request) = self.find.as_mut().and_then(|dialog| dialog.handle(action, ui)) {
    self.search(ui, request);
}
```

`FindRequest` carries the text, direction and options; `find_next` and `replace_all` are
helpers for a memo or editor's text.

## Colour and font dialogs

```rust,ignore
ui.color_dialog(self.main, self.color, Msg::ColorChosen);
ui.font_dialog(self.main, self.choice.clone(), Msg::FontChosen);
```

`color_dialog` shows the Windows ChooseColor sheet (basic and custom colours, an expanded
definition area) and sends the chosen `Color`. `font_dialog` shows ChooseFont over the faces
the app supplied (`Ui::font_families` reports the default and theme fonts with their strike
sizes) and sends a `FontChoice`.

Next: [lists, trees and grids](lists.md).
