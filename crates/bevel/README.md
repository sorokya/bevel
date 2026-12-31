# bevel

bevel is a cross-platform Rust GUI library for building desktop and browser apps that look and feel like classic 2002-era Win32 programs.

![The reading list app: a form with title and author fields, Add and Mark read buttons, a table of four books, and a status bar.](https://raw.githubusercontent.com/sorokya/bevel/master/docs/book/src/images/reading-list.png)

## Hello

This is the complete program in [examples/hello/src/main.rs](https://github.com/sorokya/bevel/blob/master/examples/hello/src/main.rs):

```rust
//! The counter example from DESIGN.md §3.1: one form, a label, a button and one message.
//!
//! It sets no fonts and switches no themes; bevel's default bundled fonts draw the text.

use bevel::{Application, Button, Handle, Label, Ui};

#[derive(Debug, Clone)]
enum Msg {
    Increment,
}

struct App {
    count: i32,
    label: Handle<Label>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Hello").size(300, 200);
        let label = form.add(Label::new("0").bounds(10, 10, 100, 20));
        form.add(
            Button::new("&Increment")
                .bounds(10, 40, 75, 23)
                .on_click(Msg::Increment),
        );
        App { count: 0, label }
    }

    fn update(&mut self, msg: Msg, ui: &mut Ui<Msg>) {
        match msg {
            Msg::Increment => {
                self.count += 1;
                ui[self.label].set_caption(self.count.to_string());
            }
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
```

![The hello window showing the count 2, an Increment button, and the Classic window frame.](https://raw.githubusercontent.com/sorokya/bevel/master/docs/book/src/images/hello.png)

```sh
cargo add bevel
cargo run
```

## What you get

- **Widgets**: labels, links, text fields, memo, buttons, check boxes, radio buttons, list box, list view, tree view, grid, property grid, picker, tabs, calendar, date and time pickers, progress, track bars, scroll bars, toolbars, status bar, menus and dialogs.
- **Themes**: Classic (drawn in code), XP and Vista (data-driven atlases), each with runtime color schemes including dark schemes. The `theme-xp` and `theme-vista` features add the XP and Vista data.
- **Docking and MDI**: a Visual Studio 2002-style `DockHost` with tool panes, document tabs, auto-hide, floating panes and saved layouts, plus classic `MdiHost` child windows.
- **Your own drawing**: a GDI-shaped `Canvas` for lines, text, images and edges, and a `Viewport` that renders with wgpu through bevel's re-exported `bevel::wgpu`.
- **Images, fonts and accessibility**: `Image` and `ImageList` for bitmaps and icons; bundled free fonts out of the box; opt-in AccessKit accessibility behind the `accessibility` feature.
- **Browser and tests**: the same app builds for `wasm32-unknown-unknown` as virtual windows, and `bevel::testing::Harness` runs apps offscreen with simulated input and pixel snapshots, no window or display needed.
- **Small and quiet**: explicit layout with bounds, anchors, align and autosize; event-driven redraw with 0% CPU when idle.

## What it can't do yet

- **Custom widgets.** The `Widget` trait is sealed for now. Compose the built-in widgets or draw your own control on a `Canvas` or `Viewport`.
- **Flow layout.** There is no flow or grid container and no margin or padding box; positions come from bounds, anchors, align, autosize and splitter/scroll containers.
- **Data binding.** The app owns its model; update widgets with silent setters when state changes.
- **A visual form designer.** `DesignSurface` is a widget for building design tools, not a designer application.
- **Complex text.** Bundled fonts cover WGL4 (Latin, Greek, Cyrillic and Turkish); there is no shaping, bidirectional layout, CJK or system font lookup. Your app supplies `.bvf` strikes for other faces.
- **Custom bitmap cursors.** Named cursor shapes are available; custom cursor images are not.
- **Pixel-exact Microsoft artwork.** The themes are original drawings; some widget states are derived rather than measured from Windows. See [docs/parity.md](https://github.com/sorokya/bevel/blob/master/docs/parity.md) for the open list.
- **Native menu bars.** On macOS the menu bar is drawn inside the window rather than in the system menu bar; bevel draws its own window frames and controls on every platform.

## Platforms and testing

bevel builds on Windows, macOS, Linux (X11 and Wayland) and the browser (`wasm32-unknown-unknown`). It needs Rust 1.88 or newer.

- **CI** runs the test suite, clippy and rustdoc on Ubuntu, Windows and macOS, plus wasm32 clippy and release-warning builds. Windows and macOS are covered by CI.
- **Linux desktops** are exercised on real X11 and Wayland windows with OS-level input in Docker (`cargo xtask linux-ui all`).
- **Browsers** are tested in Chromium with WebGL2 and WebGPU (Playwright). Firefox works but is checked by hand, not automated.
- **Performance and size** were measured on a MacBook (Metal) and a Windows laptop (DX12), as recorded in [docs/performance.md](https://github.com/sorokya/bevel/blob/master/docs/performance.md).
- **Real Windows and macOS desktops** can also be driven through `cargo xtask remote ... -- cargo xtask desktop-test` ([docs/testing.md](https://github.com/sorokya/bevel/blob/master/docs/testing.md) §4); the repository records no recent run of that suite.
- **The XP and Vista themes** were measured against local Windows XP and Vista reference captures; those captures are not part of the repository ([docs/testing.md](https://github.com/sorokya/bevel/blob/master/docs/testing.md) §5).

## Documentation

- [The guide](https://github.com/sorokya/bevel/blob/master/docs/book/src/SUMMARY.md) walks from the first app through layout, widgets, dialogs, lists, docking, drawing, keyboard, themes, background work, translation, testing, the browser and packaging.
- [API documentation](https://docs.rs/bevel): `cargo doc --open -p bevel` builds it locally; the crate docs cover the message model, layout, themes, input, tasks and the module map.
- [Examples](https://github.com/sorokya/bevel/blob/master/examples/README.md): `hello`, `gallery`, `explorer`, `mapper`, `appearance`, `ide`, `workbench`, `datadesk`, `imagedit`, `helpview`, `writepad`, `resedit`, `spy`, `notebook`, `setup`, `mail`, `reports` and the measurement baselines.
- [docs/README.md](https://github.com/sorokya/bevel/blob/master/docs/README.md): the documentation index (design, themes, parity, behavior, testing, performance).
- [CONTRIBUTING.md](https://github.com/sorokya/bevel/blob/master/CONTRIBUTING.md): building, running tests, browser and desktop test layers, environment variables and development commands.
- [CHANGELOG.md](https://github.com/sorokya/bevel/blob/master/CHANGELOG.md): pre-0.1.0 API renames.

## License

bevel is licensed under the [MIT License](https://github.com/sorokya/bevel/blob/master/LICENSE). The free font strikes in the separate [bevel-fonts](https://github.com/sorokya/bevel/blob/master/crates/bevel-fonts/README.md) crate are under their own SIL OFL 1.1 and Apache-2.0 licenses; its README and `licenses/` directory list them. No Microsoft font or artwork is included.
