# Clipboard, drag and drop

bevel keeps the system clipboard and OS file drops behind the same message model as the rest
of the UI. Dragging between two widgets uses bevel's own pointer loop, so it works in a
native window, the browser and the headless test harness.

## The clipboard

A focused `Edit` or `Memo` handles Ctrl+C, Ctrl+X, Ctrl+V and its built-in context menu. An
app-level Edit menu uses the `Ui` clipboard methods:

```rust
{{#include ../samples/src/bin/snippets.rs:clipboard-text}}
```

`set_clipboard_text` queues the text and the platform writes it after `update` returns.
`paste_into(handle)` asks the platform for text and delivers it through the widget's own
paste path; on the web this is asynchronous. `clipboard_text()` and `clipboard_has_text()`
read the last copied or written text. For the standard commands over the focused control,
`Ui::perform_edit_action(EditAction::Cut | Copy | Paste | Delete | SelectAll)` and
`Ui::edit_action_enabled(action)` route to `Edit`, `Memo`, `ComboBox` (`DropDown`),
`SpinEdit` and an open `Grid` cell editor.

### Pictures

The same clipboard carries one RGBA `Image`:

```rust
{{#include ../samples/src/bin/snippets.rs:clipboard-image}}
```

`set_clipboard_image` queues a write; the platform writes it after `update`. On Linux it is
PNG on the clipboard (X11 and Wayland), on macOS `NSImage`, and on Windows `CF_DIB`/`CF_BITMAP`.
`clipboard_image()` reads it back on desktop; on the web it returns the last picture copied
through the UI because the browser clipboard is asynchronous. `clipboard_has_image()` reports
whether a picture was seen. The harness has `clipboard_image`/`set_clipboard_image` and
never touches the desktop clipboard.

## Files dropped from the OS

A `DroppedFile` is either a path on the desktop or a name and bytes in the browser:

```rust
{{#include ../samples/src/bin/snippets.rs:files-dropped}}
```

`DroppedFile` has public `name`, `path: Option<PathBuf>` and `bytes: Option<Vec<u8>>`.
`DroppedFile::text()` decodes `bytes` as UTF-8; it returns `None` for a desktop drop because
the desktop gives a path, not bytes. A desktop app reads the file at `path` itself.

Drop targets:

- `Memo::on_files_dropped(Fn(&[DroppedFile]) -> Option<M>)`
- `Canvas::on_files_dropped(...)` and `Canvas::on_files_dropped_at(Fn(Point, &[DroppedFile])
  -> Option<M>)`, which also passes the canvas-local drop point
- `ListView::on_files_dropped(Fn(Option<usize>, &[DroppedFile]) -> Option<M>)`, which passes
  the item under the pointer (`None` for empty space, the header, a scroll bar or a group
  heading) and highlights the item while a file drag is over it
- `TreeView::on_drop` also accepts files: they arrive as a `DragData` with the file names
  joined by newlines, and the node under the pointer gives the drop position

Returning `None` ignores the drop. Only the copy operation is offered for OS drops because
the library has no cross-program move story. The handler returns a message; read the file or
update the model in `update`.

## Dragging between widgets

<img src="images/drag-drop.png" width="608" alt="The Drag and drop app: a tree with Shelves and two folders beside a report list of three books and a status line.">

```rust
{{#include ../samples/src/bin/drag_drop.rs}}
```

An in-app drag starts at a widget's drag source when the pointer moves more than
`DRAG_THRESHOLD` (Win32's 4 px `SM_CXDRAG`/`SM_CYDRAG`), so a click never turns into a drag.
The payload is `DragData` with `text: Option<String>` and `custom: Box<dyn Any>`, read back
with `downcast_ref::<T>()`. Holding Ctrl copies instead of moving; a target that refuses the
payload shows the no-drop cursor; Esc cancels the drag.

- A draggable `ListView` reports `ListViewDrag { rows, text }`.
- A draggable `TreeView` reports `TreeNodeDrag { node }`.
- `TreeView::on_drop(Fn(&DragData, NodeId, DropPosition) -> Option<M>)` receives the node and
  `DropPosition::Before`, `On` or `After`. The target node is highlighted while the payload
  is over it.
- `ListView::draggable(true)` and `TreeView::draggable(true)` are off by default; both have
  `set_draggable(bool)`. The app owns the model: in `update`, downcast its row/node ids, move
  them, and refresh both views.
- An app-defined payload uses `DragData::text(...).custom(value)`. `DragData::new().custom`
  works without text.

### Dragging text

`Memo` has text drag and drop on by default, standing in for Win32 RichEdit; a plain `Edit`
opts in because a plain EDIT control had none. `Memo::drag_and_drop(false)` or
`Edit::drag_and_drop(true)` change it. Dragging a selection shows an insertion caret at the
drop point; dropping inside the same control moves the text, while dropping into another
text control copies it. `TextDrag { text, range }` records the source range so a same-control
move adjusts the insertion index.

### Testing drops

`Harness::drag(from, to)` starts an in-app drag; `is_dragging()` and `drag_effect()` report
its state. `files_hover(point, hovered)` reports a file drag over or leaving a point so
drop-target highlights can be checked. `file_dropped(point, path)` and
`files_dropped(point, files)` deliver OS drops to the widget under the point.

## Traps

- A drop handler gets `&DragData`; use `downcast_ref`, not `downcast`, and return a message
  instead of doing the model change inside the widget callback.
- `ListView` rows are indices. After sorting or filtering, map an index back through the
  app's displayed-row list before moving data.
- `ListView::on_files_dropped` and `Canvas::on_files_dropped_at` return `Option<M>`; `None`
  refuses the drop.
- Desktop drops have `path`, browser drops have `bytes`; handle both when the app runs in
  both places.
- `set_clipboard_text` and `paste_into` are asynchronous on the web; read the result through
  the widget's callback, not immediately in `update`.

Next: [themes, colors, fonts and HiDPI](themes.md).
