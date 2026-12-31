# bevel API conventions

These rules describe the public API as it is now. Apply them to every new or changed public
item. Renames are hard renames, not deprecated aliases: bevel is pre-1.0.

## Rules

- **Constructors.** `new(args)` is the normal constructor; `from_*` converts or parses and
  returns `Result<T, bevel::Error>` when it can fail; named constructors exist only for real
  variants. Example: `Image::from_png(bytes)?`, `ProgressBar::horizontal()`,
  `Theme::classic()`, `Theme::try_xp()?`.
- **Builders, getters and setters.** Builders consume `self` and use the bare noun or
  adjective; runtime setters are silent `set_<noun>(value)`; getters are the bare noun, and
  booleans must read as a sentence: `is_` before an adjective or participle, `has_` before a
  thing. If a builder and a getter want the same bare noun, the getter keeps it and the
  builder takes `with_<noun>`. Example: `label.caption()`,
  `Label::new("").with_tooltip(...)`, `check.is_checked()`, `check.set_checked(true)`,
  `panel.with_caption("...")`; `memo.has_word_wrap()`, `memo.has_line_numbers()`,
  `surface.has_pixel_grid()`, `surface.is_snapping()`, `grid.has_visible_description()`.
- **No suffix workarounds.** There is no public `get_*`, `_value`, or `_on` getter. Example:
  `spin.value()`, `memo.has_word_wrap()`, `scrollbar.position()`, `dock.dirty_marker()`.
- **Events.** Zero-argument events take the message directly, `on_click(M) where M: Clone`.
  Events that carry a value take `impl Fn(T) -> M + 'static`. A computed zero-argument
  message uses the `_with` builder, `on_click_with(impl Fn() -> M + 'static)`. Callbacks are
  closures (`impl Fn(...)`), never `fn` pointers. Example:
  `Button::new("&OK").on_click(Msg::Ok)` and
  `Edit::new("").on_change(|text| Msg::TextChanged(text))`.
- **Selection and indices.** Single selection is `selected() -> Option<T>`,
  `set_selected(Option<T>)`; multi-selection is `selected_rows() -> Vec<T>`,
  `set_selected_rows(...)`; builders are `with_selected(...)` when the getter owns the bare
  noun. `selection()`/`set_selection(...)` is only for text ranges and free-form sets.
  Tab/page pickers use `selected_index() -> usize`/`set_selected_index(usize)`. 0-based
  positions are `usize`; stable identities are newtypes (`NodeId`, `PropertyId`, `DesignId`,
  `MdiWindowId`, `MarkId`); desktop tab order is an `i32` named `tab_order`, never
  `tab_index`. Example: `ui[list].selected()`, `ui[list].set_selected(Some(2))`,
  `ui[list].with_selected(0)` on a builder.
- **Labels.** `caption` is the visible text of a control, item or window; `text` is editable,
  cell or status content; `name` is a stable identifier. There is no `title` synonym for a
  caption. Example: `dock_panel.caption()`, `dock_panel.set_caption("Problems")`,
  `FileDialogOptions::new().caption("Open")`.
- **Images and icons.** `Image` is a decoded bitmap; `ImageList` is an indexed strip; `icon`
  is a window/form/MDI chrome icon; `image` is content or an index into an image list.
  The headless rendered frame is `testing::Screenshot`. Example:
  `MdiChild::new("Notes").with_icon(icon)`, `mdi_child.icon()`,
  `toolbar.images()`, `Harness::render()` returning `testing::Screenshot`.
- **Fonts.** A font is a `Font` plus a separate point size `u16`, never a `(Font, u16)`
  tuple. Example: `widget.font(font).font_size(10)` or
  `widget.set_font(font); widget.set_font_size(10);`.
- **Errors and persistence.** Every fallible public I/O, parse or loader API returns
  `Result<T, bevel::Error>` with a meaningful `ErrorKind`; `Option` is only for
  lookup/absence. Every persistable layout is `XxxLayout` with `save() -> String` and
  `load(&str) -> Result<Self, bevel::Error>`; hosts expose `layout()`,
  `apply_layout(&XxxLayout) -> bool` and `reset_layout() -> bool`; `Ui` wrappers follow
  `xxx_layout`/`apply_xxx_layout`/`save_xxx_layout`/`reset_xxx_layout`. Example:
  `let layout = DockLayout::load(&text)?; ui.apply_dock_layout(host, &layout)`.
- **Dialogs.** Entry points are `Ui::<name>_dialog` with typed options built by bare-noun
  methods and typed `impl Fn(ResultType) -> M + 'static` callbacks. Modal dialogs return
  `FormId`; modeless controllers return a value with `.form()`. Example:
  `ui.message_dialog(...)` and `FileDialog::open(ui, owner, FileDialogOptions::new().caption("Open"), fs, Msg::Action, Msg::Result)`.
- **Geometry.** `bounds` means position and size; `size` means size only. Widget and form
  rectangles use `bounds(x, y, width, height)` / `set_bounds`; forms use
  `FormBuilder::bounds` / `Ui::set_form_bounds(form, x, y, w, h)` and their size-only
  shorthands `FormBuilder::size` / `Ui::set_form_size(form, w, h)`. `DesignSurface` uses
  `form_size`/`set_form_size` and `creation_size`/`set_creation_size`. Scalar range controls
  use `position(i32)` / `set_position(i32)`; `ScrollBox` uses `scroll_position()` /
  `set_scroll_position(Point)`. Example: `ui.form().bounds(0, 0, 640, 480)`,
  `ui.set_form_bounds(form, 0, 0, 640, 480)` and `ui.set_form_size(form, 640, 480)`.
- **Generic `M`.** `M` appears only on types that actually emit messages (stored callbacks or
  message-carrying menus). Non-message widgets and the menu painter stay non-generic.
  Example: `Handle<Label>`, `Handle<ListView<Msg>>`, `Handle<MenuBarPreview>` with
  `MenuBarPreview::new().on_event(|event| Msg::Menu(event))`.
- **Growing public types.** Public enums that are errors/events and option structs that may
  grow are `#[non_exhaustive]`; option structs have a constructor or `Default` plus
  builders so apps can still create them. Enums apps match completely (keys, mouse buttons,
  weekdays, styles with a fixed set) are not marked. Example:
  `TooltipOptions::default().initial(delay).max_width(320)`;
  `Error::new(ErrorKind::Io, "message")`.
- **Spelling.** Public names use American spelling (`Center`, `Canceled`, `color`), even
  where an older saved file keeps its original spelling.
- **Privacy.** Internal helpers stay `pub(crate)` (or `#[doc(hidden)]` only when a
  workspace tool needs them); apps use the documented root and module surface.

## Exceptions

These remain on purpose, with their reasons:

- `Image::with_color_key`, `Image::with_auto_color_key` and `Font::with_fallback_symbols`
  return a derived copy (`with ...` reads as "a copy with this property"); no getter owns
  the bare noun, and they are transformations, not builders of an existing value.
- `Tooltip::image_from_list` is a named builder variant that takes the picture from an
  `ImageList`; `Tooltip::image()` is its getter and `with_image` its direct builder.
- `Canvas::text_with`, `Ui::text_size_with` and `Date::month_caption_with` use `_with` for
  extra explicit arguments (font/strings), not for a builder collision.
- `MenuItem::image(usize)` sets an image-list index and `image_index()` reads it;
  `MenuItem` has no bitmap image content, so `image` is not ambiguous there.
- `ProgressBar::step_by(delta)` and `step_it()` are actions (VCL `StepBy`/`StepIt`), not
  scalar position getters/setters.
- `PropertyRow::default_value` is a noun phrase (a builder setting the value a property
  resets to), not a suffixed getter.
- `PropertyRow::display_text` is the formatted value text; the bare `text` constructor owns
  that name. `Ui::tooltip_text`, `Memo::preedit_text` and `Edit::preedit_text` are
  descriptive content getters, not properties with a conflicting builder.
- `Strings` and its section structs are `#[non_exhaustive]` with `Default` and public fields:
  apps build them with `Strings::default()` and field assignment rather than builders.
