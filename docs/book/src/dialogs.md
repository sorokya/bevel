# Dialogs

A dialog is an ordinary form with a dialog border, made modal to its owner and usually
centered on the screen. Its buttons carry a `ModalResult`; closing the dialog sends the
result to the owner. bevel also provides the standard message box and the Win32-style
common dialogs for files, folders, find/replace, color and fonts.

<img src="images/dialogs.png" width="328" alt="A dialog titled Options over its owner: a display name edit box, a Show finished books checkbox, and OK and Cancel buttons.">

```rust
{{#include ../samples/src/bin/dialogs.rs}}
```

## A custom dialog

- `.border(BorderStyle::Dialog)` gives a fixed dialog frame; use `ResizableDialog` for a
  resizable one.
- `.client_size(width, height)` asks for the client area; the frame adds its caption and
  border. It avoids bottom buttons clipped by the outer size.
- `.modal(owner)` blocks the owner and its menus and popups.
- `.centered()` centers the dialog on the screen.
- `.on_result(closure)` receives the `ModalResult` that closed the form. Esc and the close
  button give `Cancel`.
- `.default(true)` makes Enter press a button; `.cancel(true)` makes Esc press it.
- `.modal_result(ModalResult::Ok)` closes the nearest modal form with that result.

A modeless dialog is a form without `.modal`; keep its `FormId` and close it with `Ui::close`.

## Message boxes

`Ui::message_dialog` sizes itself to its text, centers on the screen and blocks its owner
until it closes:

- `MessageIcon` is `None`, `Error`, `Warning`, `Information` or `Question`.
- `MessageButtons` is `Ok`, `OkCancel`, `AbortRetryIgnore`, `YesNoCancel`, `YesNo` or
  `RetryCancel`. `cancel()` reports what Esc and the close button give.
- The last argument is a closure receiving the chosen `ModalResult`, not a ready message:
  `|result| Msg::Answered(result)`. `ModalResult` is `#[non_exhaustive]`; include `_` in
  matches.

## File and folder dialogs

`FileDialog` and `FolderDialog` are live modal controllers. They must be stored by the app
while open: feed each action message back into `dialog.handle(action, ui)`, and clear the
controller when the result arrives. `FileDialog::open` and `FileDialog::save` take a
`Box<dyn FileSystem>`; desktop apps use `StdFileSystem` (available with
`#[cfg(not(target_arch = "wasm32"))]`), while tests, the browser and demos use
`MemoryFileSystem`.

```rust
{{#include ../samples/src/bin/snippets.rs:file-dialog}}
```

```rust
{{#include ../samples/src/bin/snippets.rs:file-result}}
```

`FileDialogOptions` builds with `.caption`, `.initial_dir`, `.initial_name`, `.filters`,
`.filter_index`, `.view(FileView::List | Details)`, `.show_hidden`, `.allow_read_only` and
`.show_encoding`. `FileDialogResult` has `Open { path, filter, read_only }`,
`Save { path, filter }`, `Canceled` and `Failed { message }`; matching it needs a wildcard
because the enum is non-exhaustive. `FileDialogAction` is passed to `dialog.handle`.

`FolderDialog::browse` is the Browse for Folder dialog:

```rust
{{#include ../samples/src/bin/snippets.rs:folder-dialog}}
```

Its result has `Folder { path }`, `Canceled` or `Failed { message }`. The options and results
are the same with the system picker.

With the optional `native-dialogs` feature, both dialogs use the system picker when one is
available (the Windows common item dialog, macOS `NSOpenPanel`/`NSSavePanel`, or the XDG
desktop portal on Linux). The call is still asynchronous through the same action and result
messages; `FileDialog::form()` returns `Option<FormId>` (`None` while a system picker owns
the dialog). A second request while one is open is ignored. Without the feature, on the web,
or when no system picker is running, bevel's own dialog is used. Tests can install a fake
system picker with `Ui::set_native_picker` or `Harness::set_native_picker`.

## Find and replace

`Ui::find_dialog` and `Ui::replace_dialog` open the modeless Win32 Find/Replace dialogs.
`dialog.handle(action, ui)` returns `Option<FindRequest>` when the user asks to search.
`FindRequest` carries the search text, replacement, direction and options; `find_next` and
`replace_all` are helpers for an editor buffer.

```rust
{{#include ../samples/src/bin/snippets.rs:find-dialog}}
```

```rust
{{#include ../samples/src/bin/snippets.rs:find-handle}}
```

## Color and font dialogs

```rust
{{#include ../samples/src/bin/snippets.rs:color-font}}
```

`ui.color_dialog` shows the ChooseColor sheet and sends the chosen `Color` through the
callback. `ui.font_dialog` shows ChooseFont over the faces the app registered or, with the
default bundled fonts and no app font, the bundled faces, and sends a `FontChoice`. Both are
modal centered forms and return their `FormId`.

## Traps

- A dialog whose outer `.size` is too short clips its bottom buttons. Use `.client_size` for
  fixed dialogs.
- `message_dialog` takes a result closure, not a message value.
- Keep the `FileDialog`/`FolderDialog`/`FindDialog` value in the app state while it is open.
  Dropping it loses the action handler.
- A `FileDialogResult::Failed { message }` is a real error, not a cancel; show it to the
  user. `Canceled` is the normal dismiss.
- There is no built-in text input prompt. Build a small modal form with a `Label`, an `Edit`
  and OK/Cancel buttons using `.modal(...)`, `.on_result(...)` and `.modal_result(...)`.

Next: [lists, trees and grids](lists.md).
