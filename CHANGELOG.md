# Changelog

## 0.1.0 (unreleased)

The first release of **bevel**, a cross-platform Rust GUI library for building desktop and
WebAssembly apps that look and feel like classic 2002-era Win32 programs.

bevel draws its own window frames, controls, menus and dialogs. It includes three themes —
Classic (drawn in code), XP (Luna) and Vista (Aero Basic) — each with runtime-switchable
color schemes including dark schemes. An app keeps its widgets in a retained tree:
`Application::init` builds forms and widgets, user actions become messages,
`Application::update` handles each message through typed `Handle<W>` keys, and explicit
layout (bounds, anchors, align, autosize) runs only when something changes. Idle CPU is 0%
and nothing repaints unless input, a change, a timer or an explicit request asks it to.

What is in 0.1.0:

- **Widgets:** label, link label, edit, spin edit, memo, button, check box, radio button,
  list box, list view, tree view, grid, property grid, picker, tabs, page control, month
  calendar, date/time picker, progress bar, track bar, scroll bar, scroll box, splitter,
  toolbar, tool band, status bar, menus, component palette, design surface, tooltips, and
  the common color, font, find/replace, file and folder dialogs.
- **Docking and MDI:** a Visual Studio 2002-style `DockHost` with tool panes, document tabs,
  auto-hide, floating panes and saved layouts; classic `MdiHost` and `MdiChild` windows.
- **Drawing:** a GDI-shaped `Canvas` for lines, text, images and edges; a GPU `Viewport`
  through bevel's re-exported `bevel::wgpu`; `Image` and `ImageList` for BMP and PNG art.
- **Fonts:** free pre-drawn `.bvf` bitmap strikes from the `bevel-fonts` crate, embedded by
  default for the compiled-in themes (`bundled-fonts`) and available separately with each
  face's license text. No runtime font rasterizer and no Microsoft font or artwork.
- **Browser and testing:** the same app builds for `wasm32-unknown-unknown` as virtual
  windows in one canvas; `bevel::testing::Harness` runs apps offscreen with simulated input
  and pixel snapshots.
- **Optional features:** `theme-xp`, `theme-vista`, `native-dialogs` (system Open/Save and
  folder pickers on desktop) and `accessibility` (AccessKit screen-reader wiring).

Known limits:

- Window creation uses `winit` **0.31.0-beta.5**, a pre-release. bevel pins that exact beta
  until winit 0.31 is stable; Cargo can build only one compatible winit version in a
  process, and an app that depends on a different winit major/minor may get a duplicate.
- Accessibility is **opt-in** (`accessibility` feature), adds about 3.95 MB to a native
  Linux binary, and is not wired on macOS. The `Widget` trait is sealed.
- **Not tested by hand** for this release: Firefox browser builds and real Windows/macOS
  desktops through the remote desktop tests. Automated CI covers Linux, Windows and macOS
  builds, clippy, rustdoc, wasm32 checks, Linux X11/Wayland desktop smoke tests and
  Chromium (WebGL2 and WebGPU) browser tests.
- Other current limits (no custom widgets, flow layout, data binding, complex text
  shaping/bidi/CJK, custom bitmap cursors, pixel-exact Microsoft art or native menu bars
  on macOS) are listed in the README's "What it can't do yet".

## For users of the repository before 0.1.0

- `Memo` now uses the UI font by default (as VCL's `TMemo` on a form does). Add
  `Memo::monospace(bool)`, `Memo::is_monospace()` and `Memo::set_monospace(bool)` to opt into
  the bundled fixed-width face at 10 pt when the app sets no font; an explicit widget font
  still wins.
- `bevel Classic Sans` now uses the metric-compatible Wine MS Sans Serif advance widths for
  all 217 shared characters, with one-column pair spacing and bold advances = regular + 1;
  the 2× strikes follow twice the 1× advances where the smooth outline fits. K, W, S and x
  use compact symmetric drawings inside those advances, with their accented/Cyrillic
  relatives derived from them.

People who used the repository before 0.1.0 will find the public API renamed as follows;
these are hard renames with no deprecated aliases.

| Old name | New name |
|---|---|
| `ToolButton::on_click(impl Fn() -> M)` | `ToolButton::on_click(M)` / `ToolButton::on_click_with(impl Fn() -> M)` |
| `MenuBarButton::new(kind, impl Fn() -> M)` | `MenuBarButton::new(kind, M)` / `MenuBarButton::new_with(kind, impl Fn() -> M)` |
| `ComponentPalette::on_clear/on_properties/on_hide(impl Fn() -> M)` | `on_clear/on_properties/on_hide(M)` and `*_with(impl Fn() -> M)` |
| `DockHost::on_layout_changed(impl Fn() -> M)` | `on_layout_changed(M)` / `on_layout_changed_with(impl Fn() -> M)` |
| `Grid::on_append_row/on_insert_row/on_duplicate_row(impl Fn() -> M)` | `on_*(M)` and `on_*_with(impl Fn() -> M)` |
| `Memo::on_scroll(impl Fn() -> M)` | `on_scroll(M)` / `on_scroll_with(impl Fn() -> M)` |
| `ToolBand::on_layout_change/on_customize(impl Fn() -> M)` | `on_*(M)` and `on_*_with(impl Fn() -> M)` |
| `Edit::on_escape`, `PickList::on_cancel`, `Label`/`LinkLabel::on_click`, `Button`/`MenuItem::on_click`, `RadioButton::on_select`, `FormBuilder::on_close` | Same message form; added `on_*_with(impl Fn() -> M)` |
| `FileDialog::open/save`, `FolderDialog::browse`, `Ui::find_dialog/replace_dialog` `message: fn(...)` | `message: impl Fn(...) + 'static` |
| `ListBox/ComboBox/ListView/TreeView::selection()` | `selected()` |
| `ListBox/ComboBox/ListView/TreeView/Grid/PropertyGrid/PickList::select(...)` | `set_selected(...)` |
| `Edit/Memo/SpinEdit::select(start, end)` | `set_selection(start, end)` |
| `ListBox/ComboBox::selected(row)` (builder) | `with_selected(row)` |
| `ListView::set_row_selected(row, selected)` | `set_selected_row(row, selected)` |
| `TreeView::selected_nodes()`, `select_many(...)`, `select(...)` | `selected_rows()`, `set_selected_rows(...)`, `set_selected(...)` |
| `TabControl::tab_index`/`set_tab_index` | `selected_index`/`set_selected_index` |
| `PageControl::active_page`/`set_active_page` | `selected_index`/`set_selected_index` |
| `ComponentPalette::active_page`/`set_active_page` | `selected_index`/`set_selected_index` |
| `PaletteProperties::selected_page`/`select_page` | `selected_index`/`set_selected_index` |
| `PaletteProperties::selected_component`/`select_component` | `selected`/`set_selected` |
| `ToolBandCustomize::tab`/`set_tab` | `selected_index`/`set_selected_index` |
| `ToolBandCustomize::select_band/select_category/select_command` | `set_selected_band/set_selected_category/set_selected_command` |
| `DesignItem::tab_index(i32)` / `tab_order_value()` | `with_tab_order(i32)` / `tab_order()` |
| `Ui::set_panel_dirty` | `Ui::set_dirty` |
| `Panel::get_caption()` / `Panel::caption(builder)` | `caption()` / `with_caption(...)` |
| `MonthCalendar::get_date()` / `date(builder)` | `date()` / `with_date(...)` |
| `DateTimePicker::get_date()`/`get_time()` / `date`/`time` builders | `date()`/`time()` / `with_date(...)`/`with_time(...)` |
| `SpinEdit::get_value()` / `value(builder)` | `value()` / `with_value(...)` |
| `ProgressBar::get_style/get_position/get_range` / builders | `style`/`position`/`range` / `with_style`/`with_position`/`with_range` |
| `TrackBar::get_position/get_range` / builders | `position`/`range` / `with_position`/`with_range` |
| `ScrollBar::get_position` / `position(builder)` | `position` / `with_position` |
| `GridColumn::get_width/get_alignment/get_edit` / builders | `width`/`alignment`/`edit` / `with_width`/`with_alignment`/`with_edit` |
| `Header::Column::get_width/get_alignment` / builders | `width`/`alignment` / `with_width`/`with_alignment` |
| `Grid::get_row_height(row)` / `row_height(builder)` | `row_height(row)` / `with_row_height` |
| `Memo::word_wrap_on/line_numbers_on` | `has_word_wrap`/`has_line_numbers` |
| `Memo::scroll_bars_value` / `scroll_bars(builder)` | `scroll_bars()` / `with_scroll_bars(...)` |
| `Memo::tab_stops_value` / `tab_stops(builder)` | `tab_stops()` / `with_tab_stops(...)` |
| `MenuItem::shortcut_value()` / `shortcut(builder)` | `shortcut()` / `with_shortcut(...)` |
| `DesignSurface::form_color_value()` / `form_color(builder)` | `form_color()` / `with_form_color(...)` |
| `DesignSurface::zoom_value()` / `zoom(builder)` | `zoom()` / `with_zoom(...)` |
| `DesignSurface::grid_value()` / `grid(builder)` | `grid()` / `with_grid(...)` |
| `DesignSurface::pixel_grid_on()`/`snap_on()` | `has_pixel_grid()`/`is_snapping()` |
| `DesignSurface::background_image()` / `background(builder)` | `background()` / `with_background(...)` |
| `DropDownPanel::panel_size_value()` / `panel_size(builder)` | `panel_size()` / `with_panel_size(...)` |
| `DockHost::dirty_marker_style()` / `dirty_marker(builder)` | `dirty_marker()` / `with_dirty_marker(...)` |
| `Widget::accessible_name_text`/`accessible_description_text`/`hint_text` | `accessible_name`/`accessible_description`/`hint` |
| `Widget::accessible_name`/`accessible_description`/`hint`/`tooltip` builders | `with_accessible_name`/`with_accessible_description`/`with_hint`/`with_tooltip` |
| `Widget::tooltip_content()` | `tooltip()` |
| `DockPanel::hint_text()` / `hint(builder)` | `hint()` / `with_hint(...)` |
| `Edit`/`PickList::placeholder_text()` / `placeholder(builder)` | `placeholder()` / `with_placeholder(...)` |
| `PickList::empty_text_text()` / `empty_text(builder)` | `empty_text()` / `with_empty_text(...)` |
| `ListView::view_style()` / `style(builder)` | `style()` / `with_style(...)` |
| `MenuBarPreview::preview_style()` / `style(builder)` | `style()` / `with_style(...)` |
| `Tooltip::picture()` / `image(builder)` | `image()` / `with_image(...)` |
| `PropertyRow::description_text()` / `description(builder)` | `description()` / `with_description(...)` |
| `PropertyGrid::is_drop_down()` | `has_drop_down()` |
| `PropertyGrid::description_visible()` | `has_visible_description()` |
| `Ui::message_box` | `Ui::message_dialog` |
| `DockPanel::title`/`set_title` | `caption`/`set_caption` |
| `Ui::set_panel_title` / `DockHost::panel_title` | `Ui::set_panel_caption` / `DockHost::panel_caption` |
| `MdiChild::title`/`set_title` / `Ui::mdi_set_title` / `MdiWindowInfo.title` | `caption`/`set_caption` / `Ui::mdi_set_caption` / `MdiWindowInfo.caption` |
| `ListGroup::title()` | `caption()` |
| `ToolBar::band_title()` / `ToolBand::band_title`/`set_band_title` | `band_caption()` / `band_caption`/`set_band_caption` |
| `ToolBandEntry.title` (RON field `title`) | `ToolBandEntry.caption` (still written `title`) |
| `FileDialogOptions.title` / `FolderDialogOptions.title` (field and builder) | `caption` |
| `MonthCalendar::show_title`/`set_show_title` | `show_caption`/`set_show_caption` |
| `Date::month_title`/`month_title_with` | `month_caption`/`month_caption_with` |
| `DesignItem::glyph` | `image` |
| `MdiChild::icon(builder)` / `icon_image()` | `with_icon(...)` / `icon()` |
| `ComboBox::set_leading_image` | `set_image` |
| `ToolBar`/`ListView`/`TreeView`/`ComponentPalette::image_list()`/`images_list()` / `images(builder)` | `images()` / `with_images(...)` |
| `testing::Image` / `Harness::render() -> testing::Image` | `testing::Screenshot` |
| `Harness::with_scale(w, h, scale)` | `Harness::scaled(w, h, scale)` |
| `Harness::drag_active()` | `Harness::is_dragging()` |
| `Harness::caret_blinking()` | `Harness::is_caret_blinking()` |
| `PickerBackend::available()` | `PickerBackend::is_available()` |
| `DockSide::Centre` (saved as `Centre`) | `DockSide::Center` (still saved as `Centre`) |
| `GesturePhase::Cancelled`, `FileDialogResult::Cancelled`, `FolderDialogResult::Cancelled`, `PickerOutcome::Cancelled`, `PalettePropertiesEvent::Cancelled` | `Canceled` |
| `Harness::fire_due_timers` | `Harness::run_due_timers` |
| `Theme::xp()` / `Theme::vista()` | `Theme::try_xp()` / `Theme::try_vista()` |
| `DockLayout::load` / `ToolBandLayout::load` / `PaletteLayout::load` `Result<_, String>` | `Result<_, bevel::Error>` (`ErrorKind::Layout`) |
| `Color::from_hex(&str) -> Option<Color>` | `Result<Color, bevel::Error>` (`ErrorKind::Color`) |
| `FileSystem` methods `Result<_, String>` | `Result<_, bevel::Error>` (`ErrorKind::Io`) |
| `testing::Screenshot::save_png/load_png` `std::io::Result` | `Result<_, bevel::Error>` (`ErrorKind::Io`/`Image`) |
| `Error` construction (crate-private) | `bevel::Error::new`/`with_source`, `#[non_exhaustive]` |
| `ErrorKind` | added `Layout`, `Color`, `Io`; `#[non_exhaustive]` |
| `ComponentPalette::set_layout` | `apply_layout(&PaletteLayout) -> bool`; added `reset_layout()` |
| `ToolBand::apply_layout`/`reset_layout` returning `()` | `-> bool` |
| `Ui::apply_dock_layout`/`reset_dock_layout`/`apply_tool_band_layout`/`reset_tool_band_layout`/`apply_palette_layout` | return `bool`; added `Ui::reset_palette_layout` |
| `Ui::set_form_size(form, w, h)` | Unchanged; added `Ui::set_form_bounds(form, x, y, w, h)` |
| `FormBuilder::position`/`size` | Kept as shorthands; added `FormBuilder::bounds(x, y, w, h)` |
| `DesignSurface::form_size`/`set_form_size` | Unchanged (`bounds` means position and size; `size` is size only) |
| `DesignSurface::creation_size`/`set_creation_size` | Unchanged |
| `MenuBarPreview<M>` | `MenuBarPreview` (non-generic, message-free menu model; `on_event` stays generic) |
| `ScrollBox::position()`/`scroll_to(Point)` | `scroll_position()`/`set_scroll_position(Point)` |
| `BandDragPhase`, `BandEvent`, `ToolButtonStyle`, `HoverHint`, `TextRotation` (public exports) | Internal (no longer public) |
| `ModalResult`, `MessageIcon`, `MessageButtons`, `FileDialogAction`, `FileDialogResult`, `FolderDialogAction`, `FolderDialogResult`, `FindAction`, `PickerRequest`, `PickerOutcome`, `ScrollZoomAction`, `DesignEvent`, `MenuPreviewEvent`, `PalettePropertiesEvent`, `ChipEvent`, `BandEvent` | `#[non_exhaustive]` where public |
| `FileDialogOptions`, `FolderDialogOptions`, `FindDialogOptions`, `FindRequest`, `TooltipOptions`, `Locale`, `Strings` and its section structs | `#[non_exhaustive]` (with constructors/`Default`, builders or public fields) |
