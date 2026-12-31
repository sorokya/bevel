# Your first app

This chapter builds a reading list: a form with fields for a book's title and author, an Add
button, a report list of books, a Read button, a Remove button and a status bar. It is a
small program that can do something useful, and it shows every piece a bevel app needs.

<img src="images/reading-list.png" width="528" alt="The finished reading list app: title and author fields with Add and Read buttons, a table of four books, a Remove button and a status bar reading 4 books, 2 read.">

The complete program:

```rust
{{#include ../samples/src/bin/reading_list.rs}}
```

## What each part does

**`Application`** is the whole app. `init` builds the forms and widgets and returns the
app's state. `update` receives every message from a user action. The app owns ordinary
fields; there is no shared mutable state and no `Rc<RefCell<…>>`.

**Messages** are values of one enum, `Msg`. A button click sends `Msg::Add`; changing the
selection sends `Msg::Selected(Option<usize>)`; double-clicking a row sends `Msg::Open(row)`.
All of them are handled in one `match` in `update`, so the app's behavior is easy to read.

**Handles** are typed references to widgets. `Handle<Edit<Msg>>`, `Handle<ListView<Msg>>` and
`Handle<StatusBar<Msg>>` are `Copy`, so `update` can use them without borrowing the UI.
`ui[handle]` borrows the widget for the statement.

**Setters are silent.** `ui[self.title].set_text("")` changes the edit box and repaints it,
but it does not send `Msg`; only a user action does. That is why `refresh` and `update` can
change several widgets without causing a loop.

**Building the form.** `ui.form()` returns a `FormBuilder`. `.caption` sets the title and
`.client_size(520, 320)` asks for a client area in logical pixels at 96 DPI, sized to fit
this layout. The 11 px margins and 75×23 buttons are bevel's standard dialog measurements
(`dialog_margin`, `dialog_button_width` and `dialog_button_height` in the theme metrics);
the 8 px gap before the buttons and the list column widths are chosen for this form.
`form.add(widget)` places a widget in the form's client area and returns its handle.
`form.add_to(parent, widget)` places one inside a container in the container's
coordinates.

The top panel uses `Align::Top`, the list body uses `Align::Client`, and the status bar uses
`Align::Bottom`, so the window can be resized and the list takes the remaining space. Fields
that should stretch with the window use `Anchors`: the edit boxes anchor left and right, and
the list anchors to all four edges.

**Refreshing the list.** `ListView` does not hold the app's model. `refresh` rebuilds the rows
from the `books` vector with `set_items`, restores the selection with `set_selected`, and
updates the status bar with `set_text`. The app owns the data and the widgets show a copy of
it.

**Closing the window.** There is no `on_close` handler here, so the platform's close button
closes the form and the app exits when its last form closes. The next chapter adds a close
handler that asks before throwing away changes.

## Things that trip people up

- `FormBuilder` holds a mutable borrow of `Ui`. While a `form` value is still alive, use
  `form.ui()` to reach the `Ui` instead of writing `ui[...]`. In `init` we keep `form` until
  the last `form.add_to(...)`, then call `app.refresh(ui)` after it is done.
- `ui[handle]` panics if the widget was removed. `ui.get(handle)` returns an `Option` when
  the widget may be gone.
- The `&` in a caption marks the accelerator letter (`&Add`, `&Remove`); the label shows
  without it. A list view's row text is plain data and does not parse `&`.
- `form.size(width, height)` is the outer size including the frame and menu bar; the client
  area is smaller. `FormBuilder::client_size(width, height)` requests a client size for
  dialogs.
- `ListView::on_change` gets an `Option<usize>` (row index). The app maps that index back to
  its data; a programmatic `set_selected` is silent and never sends `on_change`.

Next: [how an app is built](how-an-app-is-built.md).
