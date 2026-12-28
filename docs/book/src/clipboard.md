# Clipboard, drag and drop

bevel keeps the system clipboard and the operating system's drag-and-drop behind the same
message model as the rest of the UI: the app asks the UI to read or write, and the platform
does the work asynchronously. Dragging between two widgets is bevel's own loop, so it runs
the same way in a native window, the browser and the headless test harness.

## The clipboard

A focused `Edit` or `Memo` already handles Ctrl+C, Ctrl+X and Ctrl+V, and its built-in
context menu uses the same paths. An app-level Edit menu uses two `Ui` methods:

```rust,ignore
// Copy the focused memo's selection.
let text = ui[self.memo].selected_text();
if !text.is_empty() {
    ui.set_clipboard_text(text);
}

// Paste into it: the platform reads the clipboard and delivers the text through the
// widget's own paste path, exactly as Ctrl+V does.
ui.focus(self.memo);
ui.paste_into(self.memo);
```

`set_clipboard_text` queues the text; the platform writes it after `update` returns, so a
Copy command takes effect without waiting for the next input event. `paste_into` takes any
text widget handle and is asynchronous on the web: the text arrives later through the
widget's paste callback.

Widgets that draw their own text on a `Canvas` use the same two calls; a custom widget menu
is covered in [keyboard, focus and text input](keyboard.md).

### Pictures

The same clipboard also carries one RGBA picture (`bevel::Image`):

```rust,ignore
// Copy a picture out to another program.
ui.set_clipboard_image(picture);

// Paste a picture from another program (or from the last copy).
if let Some(picture) = ui.clipboard_image() {
    // ...
}
```

`set_clipboard_image` queues the picture; the platform writes it out after `update` returns.
On Linux it is PNG on the clipboard (X11 and Wayland), on macOS an `NSImage` and on Windows
`CF_DIB`/`CF_BITMAP`, all through `arboard`. `clipboard_image` reads the clipboard right away
on desktop platforms; on the web it returns the last picture copied through the UI because the
browser clipboard is asynchronous. The headless harness keeps its clipboard in memory:
`Harness::clipboard_image`/`set_clipboard_image` read and write it without touching the
desktop.

## Files dropped from the OS

A `DroppedFile` is either a path on the desktop or a name and bytes in the browser:

```rust
use std::path::PathBuf;

pub struct DroppedFile {
    pub name: String,
    pub path: Option<PathBuf>, // desktop
    pub bytes: Option<Vec<u8>>, // browser
}
```

`Memo`, `Canvas` and `ListView` take a drop handler. `Canvas::on_files_dropped` makes the
canvas a drop target; `Canvas::on_files_dropped_at` does the same and passes the drop point in
the canvas's own coordinates. `Memo::on_files_dropped` does the same for the editor.
`ListView::on_files_dropped` passes the item under the drop point (`None` for empty space, a
header, a scroll bar or a group heading) and the files, and highlights that item while a file
drag is over the list. The handler returns a message (or `None` to ignore the files):

```rust,ignore
let memo = form.add(
    Memo::new("")
        .on_files_dropped(|files| Some(Msg::FilesDropped(files.to_vec()))),
);
let canvas = form.add(
    Canvas::new()
        .on_files_dropped(|files| files.first().map(|file| Msg::Dropped(file.clone()))),
);

// In update:
Msg::FilesDropped(files) => {
    for file in files {
        let text = file.text().or_else(|| {
            file.path.as_ref().and_then(|path| std::fs::read_to_string(path).ok())
        });
        if let Some(text) = text {
            ui[self.memo].set_text(text);
        }
    }
}
```

`DroppedFile::text` reads the browser's bytes when they are UTF-8; a desktop app reads the
file at `path` itself, so a 0-byte or binary file can still be handled. `TreeView::on_drop`
also accepts files: they arrive as a text payload of their names, and the node under the
pointer chooses the drop position. Only Copy is offered for OS drops, because the library
has no cross-program move story.

`ListView` uses the same handler shape with the hovered item:

```rust,ignore
let grid = form.add(
    ListView::new()
        .on_files_dropped(|item, files| Some(Msg::FilesDropped(item, files.to_vec()))),
);
```

## Dragging between widgets

An in-app drag starts at a widget's `drag_source` when the pointer has moved more than
`DRAG_THRESHOLD` (Win32's 4 px `SM_CXDRAG`/`SM_CYDRAG`), so a click never turns into a drag.
The payload is a `DragData`:

- `text: Option<String>` for text targets;
- `custom: Box<dyn Any>` for the app's own data, read back with
  `data.downcast_ref::<T>()`.

Holding Ctrl copies instead of moving; a target that refuses the payload shows the no-drop
cursor; Esc cancels the drag. List and tree views use bevel's payloads:

- a draggable `ListView` reports `ListViewDrag { rows, text }`;
- a draggable `TreeView` reports `TreeNodeDrag { node }`.

The classic Explorer gesture is a list view dragging rows onto a tree folder:

```rust,ignore
use bevel::{DropPosition, ListViewDrag, NodeId};

enum AppMsg {
    MoveRows(NodeId, Vec<usize>, DropPosition),
}

let tree = form.add(
    TreeView::new()
        .draggable(true)
        .on_drop(|data, node, position| {
            let rows = data.downcast_ref::<ListViewDrag>()?.rows.clone();
            Some(AppMsg::MoveRows(node, rows, position))
        }),
);

let list = form.add(
    ListView::new()
        .multi_select(true)
        .draggable(true)
        .items([/* ... */]),
);
```

`on_drop` receives the node under the pointer and a `DropPosition`: `Before` or `After` in a
row's top or bottom quarter (reordering among siblings), `On` in the middle (moving into a
folder). The target node is highlighted in the selection colour while the payload is over it.
The app owns the model: in `update` it downcasts its own ids from the row indices and moves
them, then rebuilds the tree and list. Nothing moves automatically.

`ListView::draggable` and `TreeView::draggable` are off by default. Both have silent setters
(`set_draggable`); an app-provided payload uses `DragData::text(...).custom(value)` and the
drop target reads it back with `downcast_ref`.

## Dragging text

`Memo` has text drag and drop on by default, standing in for Win32 RichEdit; a plain `Edit`
opts in because a plain EDIT control had none:

```rust,ignore
let log = form.add(Memo::new("").drag_and_drop(false)); // a read-only log pane
let field = form.add(Edit::new("").drag_and_drop(true));
```

Dragging a selection shows an insertion caret at the drop point. Dropping inside the same
control moves the text (the source selection is removed first); dropping into another text
control copies it. The payload's `TextDrag { text, range }` records the source range so a
same-control move can adjust the insertion index. `Edit::drag_and_drop(false)` and
`Memo::set_drag_and_drop(false)` turn it off.

## Testing drops

The harness can drive all three paths: `drag(from, to)` starts an in-app drag,
`drag_active()` and `drag_effect()` report its state, `files_hover(point, hovered)` reports a
file drag over or leaving a point (so drop-target highlights can be checked), and
`file_dropped(point, path)` or `files_dropped(point, files)` deliver OS drops to the widget
under the point. The Explorer tests use these to assert the list-to-tree message.

Next: [keyboard, focus and text input](keyboard.md).
