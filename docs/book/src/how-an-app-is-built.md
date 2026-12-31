# How an app is built

A bevel app is a state machine around a retained widget tree. The widgets send messages;
`update` changes the app state and then writes the changed values back into the widgets.

## Messages and handles

`Application::init` creates forms and widgets. Every event callback is given to the widget
builder and carries a value of the app's `Message` type:

- A zero-argument event takes the message directly, `Button::new("&Add").on_click(Msg::Add)`.
  The message type must be `Clone` for these callbacks.
- An event with a value takes a closure or function, `Edit::new("").on_change(Msg::Filter)` or
  `.on_change(|text| Msg::Filter(text))`.
- A computed zero-argument message uses the `_with` builder, for example
  `Button::new("&New").on_click_with(|| Msg::Add(next_id()))`.

The widget returns a typed `Handle<W>`. `Handle` is `Copy`, `Eq` and `Hash`, so an app stores
handles in its state and uses them in `update`. `ui[handle]` gives `&mut W` and panics if the
widget was removed; `ui.get(handle)` gives `Option<&mut W>`. `ui.remove(handle)` removes a
widget and its children, closes its open popups and makes its handle stale.

**Programmatic setters are silent.** Every widget has the common runtime setters
`set_visible(bool)`, `set_enabled(bool)`, `set_bounds(x, y, w, h)`, `set_anchors`,
`set_font(Font)`, `set_font_size(u16)`, `set_cursor_shape(Cursor)`, `set_accessible_name`
and `set_tooltip`; widget-specific setters are `set_caption`, `set_text`, `set_items`,
`set_selected` and the rest. They change the widget and repaint it without sending a
message. Only user input (clicks, typing, selection, keys) sends messages. This rule prevents
an `update` from triggering itself in a loop.

`Ui` methods also handle cross-widget work: `ui.focus(handle)`, `ui.close(form)`,
`ui.remove(handle)`, `ui.message_dialog(...)`, `ui.popup_menu(...)`, layout and docking
operations. Widget-internal state such as scroll position, caret, tree expansion and dock
layout lives in the widget; the app reads and sets it with getters and setters when it needs
to.

## Closing a window

Without an `on_close` handler, the platform close button closes the form. When the last form
closes, the app exits.

With `.on_close(message)`, the close request only sends the message. The app decides what to
do and calls `ui.close(form)` itself. This is how an editor asks about unsaved changes:

<img src="images/close-confirm.png" width="460" alt="The Notes window with a modal warning asking whether to save changes, with Yes, No and Cancel buttons.">

```rust
{{#include ../samples/src/bin/close_confirm.rs}}
```

`ui.message_dialog` creates a modal message box over the owner form, sizes it to the text and
centers it on the screen. Its last argument is a closure receiving the chosen `ModalResult`,
not a value message. `MessageButtons` has `Ok`, `OkCancel`, `AbortRetryIgnore`, `YesNoCancel`,
`YesNo` and `RetryCancel`. The close button and Esc give the cancel result when one exists.

A modal form of the app's own uses the same pattern:

- `BorderStyle::Dialog` gives a fixed dialog frame and `BorderStyle::ResizableDialog` a
  resizable one.
- `.modal(owner)` blocks the owner and its popups.
- `.centered()` centers the dialog on the screen.
- `.on_result(closure)` receives the `ModalResult` from the button that closed it.
- `Button::modal_result(ModalResult::Ok)` closes the nearest modal form with that result;
  `.default(true)` makes Enter press the button and `.cancel(true)` makes Esc press it.

## Form building and borrowing

`FormBuilder` borrows the `Ui` for as long as the builder value exists. A common first
compile error is:

```text
cannot borrow `*ui` as mutable more than once at a time
```

because the code calls `ui[handle]` or `ui.set_menu_images(...)` while the `form` variable is
still alive. Either finish adding to the form first, or reach the same `Ui` through the
builder:

```rust
{{#include ../samples/src/bin/snippets.rs:form-ui}}
```

The tree widget's content can only be changed through `Ui`, and `form.ui()` returns that
same mutable `Ui` without ending the form. Once the last `form.add(...)` is done, the borrow
ends and `ui[...]` works again. Store `form.id()` in a field before the builder goes away if
the app needs to close, focus or query the form later.

## A small checklist for a new app

1. Write the `Msg` enum first. Each variant is one action the user can take.
2. Write the app struct with the handles it needs in `update`. Copy handles out of `init`
   into the struct.
3. Build the form and widgets in `init`; wire every user event to a message.
4. In `update`, match the message, change the model, and write only what changed back into
   the widgets with silent setters.
5. Add `on_close` if the app has unsaved data, and `on_result` on modal dialogs.
6. Run the app with `bevel::run::<App>()`; in the browser the same call mounts a canvas.

Next: [layout](layout.md).
