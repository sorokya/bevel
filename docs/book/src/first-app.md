# Your first app

This chapter walks through `examples/hello`, the counter from `DESIGN.md` §3.1, line by line.
It is the smallest complete bevel app: one form, a label, a button and one message.

```rust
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

## The pieces

**`Application`** is the app. `init` builds the initial UI and returns the app's state;
`update` receives every message. `type Message` is the set of everything that can happen,
as an enum. The app owns ordinary fields (`count`, `label`) — no shared mutable state and no
`Rc<RefCell<…>>`.

**The font.** bevel's default `bundled-fonts` feature embeds the free faces for the
compiled-in themes (DESIGN.md §9.2), so this example sets no font and still draws readable
Classic text; adding `theme-xp` or `theme-vista` and calling `ui.set_theme(...)` switches to
those faces automatically. An app can supply its own `.bvf` strikes with `set_font` and
`set_theme_font` (the `bevel-fonts` crate has the free ones, with their license texts) or turn
default features off to embed no font data. Without a font and without the feature, bevel logs
what to do and draws no text.

**`ui.form()`** creates a top-level window and returns a `FormBuilder`. `caption` sets the
title; `size` sets the outer size in logical pixels at 96 DPI. `add` places a widget in the
form's client area and returns a typed `Handle<W>`.

**`Label::new("0")`** is a static text widget. `.bounds(10, 10, 100, 20)` is its position and
size relative to the client area. `Button::new("&Increment")` is a push button: the `&` marks
the `I` accelerator, and `.on_click(Msg::Increment)` makes a click (or Alt+I) send that
message.

**`Handle<Label>`** is the app's reference to the label. It is `Copy`, so `update` can use it
without borrowing the UI. `ui[self.label]` borrows the widget; `set_caption` is a setter: it
changes the text and repaints, but it never sends a message, so `update` cannot loop back
into itself.

**`bevel::run`** starts the platform event loop and opens a native window per form on
desktop. In the browser it fills the page body; `bevel::run_in` mounts into a specific
element.

## An application icon

A sizeable form can show a 16×16 icon in the caption's system-menu cell. bevel ships no
application icons, so the app supplies original art as an `Image`:

```rust
use bevel::{Image, Ui};

fn icon() -> Image {
    // 16×16 RGBA pixels, top row first (for example a decoded `.png` with
    // Image::from_png). This one is a solid blue square.
    Image::from_rgba(16, 16, [0x0a, 0x24, 0x6a, 0xff].repeat(256)).expect("16×16 RGBA")
}

fn taskbar_icon() -> Image {
    // 256×256 RGBA pixels: the large icon the OS shows in its taskbar and Alt+Tab.
    Image::from_rgba(256, 256, [0x0a, 0x24, 0x6a, 0xff].repeat(256 * 256))
        .expect("256×256 RGBA")
}

fn build(ui: &mut Ui<()>) {
    ui.form()
        .caption("Hello")
        .icon(icon())
        .taskbar_icon(taskbar_icon())
        .size(300, 200);
}
```

Clicking the icon opens the window's system menu (Restore, Move, Size, Minimize, Maximize,
Close); double-clicking it closes the window. Dialog and tool-window frames show no
caption icon, as Win32's `DS_MODALFRAME` and small tool captions do. `icon` is the 16×16
caption picture. `taskbar_icon` is given to the OS at its own size, unscaled: on Windows it
is the large `ICON_BIG` icon (256×256 is the largest Windows uses), and on X11/Wayland, which
have one window icon, it is the picture the desktop scales for its taskbar. Without
`taskbar_icon`, the caption art is used as the OS icon as before, doubled to 32×32 when it is
smaller; the browser has no native window icon. MDI child frames use `MdiChild::with_icon` for the
same caption cell and system menu.

To match the window to its `.desktop` file and icon theme on Linux, name the application's
desktop id on the `Application` implementation:

```rust
impl Application for App {
    // ...
    fn app_id() -> Option<&'static str> {
        Some("hello")
    }
}
```

Wayland receives it as the `xdg_toplevel` app id and X11 as both parts of `WM_CLASS`. Name
the packaged `.desktop` file and its `Icon=` entry after the same id. winit 0.31's Wayland
backend also passes the window icon through the compositor's `xdg_toplevel_icon_manager_v1`
when it is offered (one ARGB8888 picture at scale 1); when the compositor does not offer
that protocol, the desktop uses the app id to find the installed `.desktop` file and icon.

## The headless test

The example also tests itself without a display:

```rust,ignore
use bevel::testing::Harness;

let mut harness = Harness::<App>::new(320, 240).expect("a GPU adapter");
let label = harness.app().label;
let center = bevel::Point::new(8 + 4 + 10 + 37, 8 + 4 + 19 + 40 + 11);
for _ in 0..3 {
    harness.click(center);
}
assert_eq!(harness.app().count, 3);
assert_eq!(harness.ui()[label].caption(), "3");
harness.assert_snapshot("counter_3");
```

The harness lays out forms and injects input, then renders through a GPU adapter for
snapshot comparisons. See [testing](testing.md).

Next: [the widgets tour](widgets.md).
