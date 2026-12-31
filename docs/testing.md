# Testing

bevel is tested in four layers, from cheapest to most realistic (DESIGN.md §16).

| Layer | Command | Runs on | What it proves |
| --- | --- | --- | --- |
| In-process harness | `cargo test` | anywhere with a GPU or software adapter | widgets, input routing, painting (snapshots) |
| Linux desktops | `cargo xtask linux-ui` | Docker | real windows and OS-level input on X11 and Wayland |
| Browsers | `cargo xtask web-test` | Node + Playwright | the WASM build in Chromium (WebGL2, WebGPU) |
| Physical machines | `cargo xtask remote` | your Windows and macOS machines over SSH | everything above on the real OS, plus `desktop-test`: real windows and OS input |

CI runs the first three on every push. The reference VMs in §5 are a measurement source, not a
CI layer: they need the owner's Windows installation media.

## Guide samples and pictures

The Rust samples in `docs/book` are complete programs in the workspace crate
`docs/book/samples` (one binary per sample, plus `snippets.rs` for short excerpts). The
chapters include them with mdBook `{{#include}}`; `cargo test --workspace` and clippy compile
them automatically, and `mdbook build docs/book` builds the guide with no network access or
plugins.

`docs/book/src/images/` holds the README and guide pictures. They are rendered offscreen from
the samples with `bevel::testing::Harness` at 1×, each pixel doubled into a deterministic
palette PNG, and shown at half width in HTML; the HiDPI section of the themes chapter also
has a native 2× pair. The same command rewrites the hello code block of both READMEs from
`examples/hello/src/main.rs`:

```sh
cargo xtask guide-pictures             # rewrite pictures and both README hello blocks
cargo xtask guide-pictures --check     # report out-of-date READMEs or missing/changed pictures
```

Like the snapshot tests, `--check` allows a small per-channel tolerance for GPU gradient
rounding so the pictures pass on both a hardware GPU and software lavapipe. Review changed
images before committing them.

## 1. In-process harness and snapshots

`bevel::testing::Harness` runs an app on an in-memory virtual desktop. Simulated pointer input
goes through the same hit testing, mouse capture and message dispatch as real windows, and
frames are rendered offscreen:

```rust
let mut harness = Harness::<App>::new(320, 200)?;
harness.click_widget(app_button);
assert_eq!(harness.ui()[label].caption(), "1");
harness.press_key(Key::Tab, Modifiers::NONE);
harness.type_text("hello");
harness.assert_snapshot("after_click");   // tests/snapshots/after_click.png
```

Keyboard input (`press_key`, `type_text`, `ime_preedit`, `ime_commit`) goes through the same
dialog keyboard handling as real key events. The harness has an in-memory clipboard
(`clipboard`, `set_clipboard`), and finds widgets by accessible name (`find`).

- A snapshot that differs (by more than ±2 per channel, which allows for GPUs interpolating
  gradients differently) fails the test and leaves `<name>.new.png` next to the snapshot.
- `BEVEL_UPDATE_SNAPSHOTS=1 cargo test` writes new and changed snapshots. Look at them before
  committing.
- Without a GPU, wgpu uses a software adapter: lavapipe on Linux (`mesa-vulkan-drivers`),
  WARP on Windows. The same snapshots pass on an Intel GPU and on lavapipe.

Tests: `crates/bevel/tests/harness.rs` (windows and pointer), `keyboard.rs` (keyboard
navigation, accelerators, Edit, clipboard), `widgets.rs` (every widget state in both schemes,
Align), `hidpi.rs` (1×/2× frames, theme atlas and font strikes, and a mid-run
`Harness::set_scale_factor` compared with a fresh harness), `themes.rs` (the XP/Vista widget,
frame and menu snapshots for every scheme at 1× plus a 2× set, the frame-geometry regressions:
transparent rounded top corners at 1×/2×, continuous XP bottom miter joins, square borderless
maximized XP/Vista windows, the Vista caption glyph/close-face states, and the theme-switch
tests: Classic → XP → Vista → XP → Classic compared with a fresh harness, scheme changes, a
scheme loaded from RON, and missing parts/roles), `part_coverage.rs` (records every part name the
widgets request through `testing::record_requests` and fails if XP or Vista lacks one),
`property_grid.rs` (the Object Inspector's grid: navigation, inline editing and integer
validation, drop-down lists, nested rows, the divider, scrolling, silent setters,
accessibility and the Classic/XP/Vista/2× snapshots), `design_surface.rs` (the form-design
surface: click/Shift+click/marquee selection, grid snap and Alt bypass, every resize handle
with its minimum size, keyboard nudges, delete, palette creation, tray layout, filled
scrolling, the face-colored client and black dots, and Classic/XP/Vista snapshots), `command_bars.rs` (the opt-in flat
command-bar style: an open menu with icons, checks, radios and disabled items in Classic,
Luna and Vista, at 1× and 2×, plus a flat toolbar's hot, pressed and checked buttons), and the
tests in `examples/hello`, `examples/gallery`, `examples/explorer`, `examples/appearance`,
`examples/ide` (including designer drag/undo, palette creation and inspector sync),
`examples/workbench` (including designer drag/undo and Toolbox/tray creation) and
`examples/datadesk` (navigator, insert/post/cancel, edit cancel, header sort, the SQL
filter/order and a snapshot per theme), `examples/imagedit` (each tool's effect on the
pixel buffer, the rubber-band preview, flood-fill bounds, selection move/copy/paste, undo,
zoom and grid rendering, the BMP round trip, palette clicks and a snapshot per theme), and
`examples/helpview` (contents expansion and history, the index and Topics Found, word search
with each option, link clicks, Hide/Show, favorites, wheel and scroll bar, and a snapshot per
theme plus the Search view with highlight), `examples/writepad` (typing and Undo, bold with
the format bar, alignment, ruler marker drags and tab stops, the Paragraph dialog, Date and
Time with the fixed clock, the View toggles relaying the page, Find/F3, the theme cycle, and
Classic/XP/Vista plus Font/Paragraph/tooltip snapshots), `examples/resedit` (the Resource View tree and
document opening, dialog properties and Format alignment, Ctrl+D tab order, the modal Test
Dialog, string and accelerator edits with key capture, the `.rc` dump, and Classic/XP/Vista
dialog snapshots plus the string table), `examples/spy` (window-tree labels and expansion,
the finder drag and its live fields, the property tabs, logging start/stop with the timer
stopping, the message filter and Clear, and the frame/finder/options snapshots),
`examples/notebook` (cascade/tile geometry, activation by click and Ctrl+F6, maximizing into
the menu bar and restoring, minimized icon bars, Ctrl+F4, the Window list check and More
Windows, caption consistency against the main window, and cascaded/maximized/tiled/minimized
snapshots), and `examples/setup` (the
page flow and skipped Custom page, the license gate, feature-menu state and required space, the
folder and disk-space dialogs, the install timer stopping, cancel confirmation, Enter/Esc, the
hidden theme accelerator, and Welcome/Custom Setup/Installing/Disk Space snapshots), and
`examples/mail` (folder filtering and the folder bar, sorting, the read timer, reply
prefilling and quoting, Send → Outbox → Send/Recv → Sent Items, Delete, Find, news threads,
the Options pages, and the main/Compose/progress/Options snapshots).
`examples/reports` (band stacking, placing and editing components, the band splitter, DB Field
binding, preview pagination and navigation, the settings dialog's orientation and margins, and
designer/preview/settings snapshots).
`tests/grid.rs` covers the data grid itself:
navigation, editing commit/cancel, check cells, column and row resizing, row selection,
header clicks, silent setters, a 100 000-row virtual source and Classic/XP/Vista snapshots.

The XP/Vista assertions in `hidpi.rs`, `themes.rs` and `part_coverage.rs` need their theme
features; the theme suite runs with both:

```sh
cargo test -p bevel --features theme-xp,theme-vista --test themes
cargo test -p bevel --features theme-xp,theme-vista --test part_coverage
cargo test -p bevel --features theme-xp,theme-vista --test hidpi
BEVEL_UPDATE_SNAPSHOTS=1 cargo test -p bevel --features theme-xp,theme-vista --test themes
```

`themes` covers the full widget-state × theme × scheme matrix at 1× and a representative 2×
set; `part_coverage` walks the states the widgets paint and fails for a missing XP/Vista state,
with an explicit allow-list for intentional Classic fallbacks. Every Classic snapshot must
stay byte-identical when theme art changes; inspect new XP/Vista PNGs against the untracked
references before committing them.

The XP and Vista fidelity harnesses crop the reference screenshots, render the real frames
and part sheets through the nine-slice path and print per-region mean/max per-channel error
(informational, not a pass/fail gate):

```sh
cargo test -p bevel --features theme-xp xp_fidelity -- --nocapture
cargo test -p bevel --features theme-vista vista_fidelity -- --nocapture
# BEVEL_XP_REFERENCE / BEVEL_VISTA_REFERENCE point at the reference directory;
# the tables and ×4 side-by-side crops land under $CARGO_TARGET_DIR/m4-review/.
```

The gallery, explorer, appearance, ide, workbench, datadesk, imagedit, helpview, writepad,
setup and reports examples enable the theme features themselves and use bevel's bundled free
faces; their snapshots include the XP and Vista frames and the switch back to Classic.

The committed theme atlases and recipes have their own checks:

```sh
cargo test -p atlas-gen                 # recipe primitives, validation and determinism
cargo run -p atlas-gen -- all --check   # regenerate in memory and byte-compare both themes
```

`all` is the default and `--check` is the original-art guard: it also rejects a hand-edited
PNG, a pattern wider or taller than 16 cells, one with more than four symbols, and a gradient
with more than eight stops. CI runs both, plus clippy and the tests for bevel with the default
(Classic-only) features and with `--all-features`, on native and for
`wasm32-unknown-unknown`.

CI also runs `cargo xtask check-links`, which checks relative links between repository Markdown
files.

Release builds must also be warning-free. Code used only by `debug_assertions` checks (the
theme-atlas stretch guard, for one) disappears in release, which turns it into dead code
there while debug builds stay quiet. CI's `release-warnings` job builds with `-D warnings`:

```sh
RUSTFLAGS="-D warnings" cargo build --workspace --release --locked
RUSTFLAGS="-D warnings" cargo build -p bevel --release --all-features --locked
RUSTFLAGS="-D warnings" cargo build --workspace --exclude xtask --release --locked \
    --target wasm32-unknown-unknown
```

A release-mode timing test measures the one-off theme costs (decode, first recolored upload,
and an edited scheme's recolor/upload); it is ignored by default:

```sh
cargo test --release -p bevel --all-features \
    theme::recolor::tests::time_builtin_theme_load_and_scheme_switch -- --ignored --nocapture
```

Snapshots are the same on every platform. Shortcuts that bevel maps through its
command-key modifier use Command on macOS and Ctrl elsewhere, so tests press them with
`bevel::testing::command_modifiers()`; shortcuts that stay Ctrl on every platform (such as
Ctrl+Tab) use `Modifiers::CTRL` directly.

## 2. Linux desktops in Docker

```sh
cargo xtask linux-ui            # both; or `x11` / `wayland`
```

Builds the image in `tools/linux-ui/` (Ubuntu 24.04, Mesa's software Vulkan) and runs
`tools/linux-ui/smoke.sh` in it. Outside the container, `BEVEL_SMOKE_ROOT` and
`BEVEL_SMOKE_OUT` override its `/src` tree and output folder, and `BEVEL_SMOKE_DISPLAY` and
`BEVEL_SMOKE_RUNTIME_DIR` choose the X11 display and Wayland runtime directory. For each
desktop it runs the `smoke-app` counter (`tools/smoke-app`, the original hello test program
with logging) as native windows and:

1. clicks Increment three times with OS-level input and checks that three messages reached
   `update` (the app logs them with `RUST_LOG=bevel::dev=debug`);
2. drags the caption and checks that the window manager moved the window;
3. saves a screenshot;
4. clicks the close button and checks that the app exits.

On X11 the root window is set to `#008080` with `xsetroot`; after the gallery switches to XP
and Vista, the smoke test samples the window's top-corner pixels and fails unless they show
that desktop color (not black), proving the SHAPE bounding region matches the rounded
caption art. Switching back to Classic checks that the shape was cleared so the corner is
window pixels again.

Then it runs the gallery example and drives it with the OS keyboard: an accelerator, typing,
Copy and Paste through the desktop's clipboard, Enter, Esc, Space and scheme switching. It
switches the whole theme through View → Theme (XP Luna Blue, its Olive Green scheme, Vista
Aero Basic) and back to Classic, checking each status line the gallery logs. It opens the
gallery's menus with a click, a right click and the keyboard.

Then it runs the explorer example, which logs every message it handles. It opens the address
box's list (a popup window) with a click and picks a row, opens it again from the keyboard
(the Address label's accelerator, Alt+Down, Down, Enter), opens the context menu near the
window's bottom (the menu reaches below the window) and picks New Folder, and opens and
cancels the modal Options dialog from the View menu. It waits until bevel logs the popup as
shown (and for the dialog's window) before sending input: a fixed sleep raced the window's
mapping on a loaded machine, and on X11 the New Folder point is clicked in the popup's own
coordinates because a window-relative point misses when the window is placed low enough for
the menu to flip up. On Wayland, where the popup has no window of its own to point at, the
smoke moves the floating explorer window to the top-left first and waits for the compositor
to report it there, so the menu always opens downward under the window-relative point.
A wait that times out prints the app's last log lines and the focused window (and, on X11,
the mapped popup windows), which tells a lost key from a click that missed its popup.

A popup that appears under the still pointer gets a pointer enter from the backend, not a
move (X11 sends `XI_Enter`, Wayland `wl_pointer.enter`; Win32 sends no `WM_MOUSEMOVE` there).
Bevel records the position so a click that follows without motion lands on the right row, but
does not pass the enter to the popup's contents: acting on it re-highlights the row or menu
item under the pointer and can undo a keyboard selection made just after the list opened
(the explorer's Alt+Down, Down, Enter then picked the row the pointer sat on). The harness
covers this with `Harness::pointer_enter` in `crates/bevel/tests/lists.rs`.

Then the ide example (`Bevel Studio`): View → Float Active Pane (Ctrl+Shift+F on X11; the
menu on Wayland) opens a native floating tool window. On X11 the smoke drags its title bar
over the main window's center and waits for the pane to re-dock, then pins/hovers the edge
tab. On Wayland it double-clicks the in-client title bar and uses the same pin/flyout path,
as DESIGN.md §5.4 describes. It runs the ide with `BEVEL_DOCK_PIN=1`, clicks the pushpin at
the window point the ide logs and waits for its `auto-hidden` log line, so the step fails
rather than silently missing a guessed point. Screenshots and the dock log lines check each
step.

The workbench example then opens its real window and runs Build → Build Solution with the OS
keyboard, waiting for its `Build succeeded` log line and saving a screenshot. (Its build log
is appended by an app timer, not in `update`.)

Last it runs the mapper example, which logs its messages and what they did. It picks a tile
on the palette (a Canvas), paints a stroke on the map (a Viewport) with a left drag, scrolls
with a right drag and the wheel, zooms with the track bar, generates a map on a background
thread behind a progress dialog, starts the water animation, and loads the sample through
`ui.spawn`. It turns the wheel both ways, checking that tilting it right arrives as a
positive `HorizontalWheel`. Then File, Exit must end the process within 2 seconds,
although the animation is running and a 3-second app timer is pending. `tools/wl-input`
takes `right-down`, `right-up`, `wheel <notches>` and `hwheel <notches>` for this.

| Desktop | Display | Window manager | Input | Screenshot |
| --- | --- | --- | --- | --- |
| X11 | Xvfb | Openbox | xdotool (XTEST) | ImageMagick `import` |
| Wayland | sway, headless backend | sway | `tools/wl-input`: a persistent wlroots virtual pointer; `wtype` for keys | grim |

On X11 the smoke starts Xvfb, waits for `xdpyinfo`, then runs Openbox with
`--startup "touch .../wm-ready"` and waits for that marker instead of sleeping a fixed time.
Openbox drops the MapRequest of a window that maps while it is still initializing: the client
stays unmapped for good, so `xdotool search --onlyvisible` never finds it (the first step then
failed with `no window matching ^Hello$ appeared`). `--startup` runs after Openbox has taken the
root window over and scanned it, so the marker is a real readiness signal rather than a longer
timeout. If a window wait does fail, `find_window` prints the app's log tail, whether its
process is still running, the map state of any windows with the title (an existing but
`IsUnMapped` window is the WM race) and `xwininfo -root -tree`.

Each `wtype` run creates a new virtual keyboard. After sway switches to it, the app never
sees its first key press: sway re-enters the window with that key already held, and winit
treats it as already down. `smoke.sh` therefore starts each run with a throwaway Shift tap,
then waits 100 ms for sway to finish switching keyboards: without the pause an occasional real
key was lost instead. A real keyboard doesn't do this.

`RUST_LOG=bevel::input=trace` logs every key event as winit delivers it.

Screenshots and logs land in `target/linux-ui/`. The first run compiles everything inside the
container; the `bevel-cargo` and `bevel-target` Docker volumes cache it after that.

## 3. Browsers (Playwright)

```sh
cargo xtask web-test            # `--update` to accept new screenshots
```

`cargo xtask web-test` (and `cargo xtask measure --web`) picks a free localhost port for the
build server and passes it to Playwright as `BEVEL_WEB_PORT`, so several checkouts or
worktrees can run the browser tests at the same time without serving each other's builds.
Playwright never attaches to a server it did not start (`reuseExistingServer` is false); a
direct `npx playwright test` uses the old fixed defaults (8091, or 8092 for measurements)
unless `BEVEL_WEB_PORT` is set.

Installs Playwright and its browsers on first use (`tests/web/node_modules`), builds the hello,
gallery, explorer, mapper, appearance, ide, workbench, datadesk, imagedit, helpview, writepad,
resedit, spy, notebook, setup, mail and reports examples for the web, serves them (hello at `/`, the others at
`/gallery/`, `/explorer/`, `/mapper/`, `/appearance/`, `/ide/`, `/workbench/`, `/datadesk/`,
`/imagedit/`, `/helpview/`, `/writepad/`, `/resedit/`, `/spy/`, `/notebook/`, `/setup/`, `/mail/` and `/reports/`), and runs
`tests/web/*.spec.ts` in three projects: Chromium (WebGL2), Chromium with WebGPU enabled, and
`chromium-2x`, which runs only `gallery-2x.spec.ts`. That project sets `deviceScaleFactor: 2`
and captures `gallery-2x.png` at device resolution (1080×840 rather than 540×420 CSS pixels) to
cover the 2× browser case. The canvas's backing store must be
`CSS size × ui_scale` (the web platform derives it itself; Chromium's
`devicePixelContentBoxSize` reports CSS pixels), its CSS size stays `100%`, and
`image-rendering: pixelated` keeps fractional DPRs nearest. The spec checks that sizing and
decodes the committed PNG to assert every 2×2 block is uniform (±2 per channel), so a blurry
1×-canvas upscale fails. A second test opens contexts at DPR 1/1.25/1.5/2 and checks the 125%
1× backing and 150% 2× backing (and that fractional screenshots invent no new colors).
Run just that case with `cargo xtask web-test --project=chromium-2x`.

`gallery.spec.ts` types, copies and pastes through the browser's Clipboard API (the test
grants the clipboard permissions), uses accelerators and Enter, and switches the whole theme
through View → Theme (XP Luna Blue, Luna Olive Green, Vista Aero Basic) and back to Classic,
checking the gallery's console log lines and failing on any console error **or bevel warning**
while the atlas is decoded and recolored (Chromium's WebGL driver adds unrelated `ReadPixels`
performance warnings for screenshots). `explorer.spec.ts` opens a menu and a submenu, the
address box's list, a folder, and a delete confirmation (a modal message box).
`appearance.spec.ts` switches the editor through Classic, XP and Vista and back, screenshots
each theme, and fails on any console error or bevel warning (including atlas decoding). Its
frame waits are the app's repaint: the editor shows the whole scheme as RON in one read-only
edit box, which is about 10,000 characters for the XP and Vista schemes, and an edit box
needs a caret x for every character. Measuring each prefix made that quadratic: a theme
switch took 11 s to present its frame in a dev WASM build, so the spec ran 18–29 s and its
frame waits timed out when the machine was busy. `text::prefix_widths` walks the text
once, and each step is a frame behind the click in tens of milliseconds (the whole spec takes
about a second; 1.0–1.7 s with six of eight cores busy). If it ever times out in `andFrame`
again, look at what the app paints before raising the timeout: the wait measures the repaint,
not the test.
`ide.spec.ts` selects a control in the form designer (the Object Inspector follows), then
switches to XP through View → Theme and screenshots the IDE shell in both themes. It then
floats the Object Inspector through View → Float Active Pane (a virtual tool window over the
main one), pins the Project Manager and hovers its left auto-hide tab, capturing
`ide-floating`, `ide-autohide` and `ide-flyout`. `workbench.spec.ts` opens the designer from
the Start Page, selects a control, switches to XP and back, and runs Build → Build Solution,
capturing the Start Page, designer, selection, XP and build frames.
`datadesk.spec.ts` moves to the next record through the navigator, sorts by the Name header
and opens the SQL page, capturing each frame at the form's 980×610 size. `imagedit.spec.ts`
picks a palette color and paints on the canvas, then zooms in and hides the pixel grid,
capturing the opening window, a stroke, the zoom and the grid-off frame. `helpview.spec.ts`
clicks a Contents book, the opening page, the first link and Back, capturing the window,
Contents, the linked page and the return. `resedit.spec.ts` opens the string table from the
Resource View tree and captures the dialog editor and the table at the form's 900×620 size.
`spy.spec.ts` expands the Shell Window tree node, opens the message log from the toolbar and
drags the finder over its preview, capturing the frame, the expanded tree, the log and the
finder mid-drag. `writepad.spec.ts` opens the Classic word processor, cycles to XP with the
demo's Ctrl+Shift+T, and captures both frames at 611×430. `notebook.spec.ts` captures the cascaded MDI children and clicks a child's
caption to activate and raise it. `setup.spec.ts` clicks Next on Welcome, accepts the license and clicks Next
again, capturing Welcome, License Agreement and Customer Information. `mail.spec.ts`
captures the three-pane main window at 920×620 in Classic and after the same Ctrl+Shift+T
cycle in XP. `reports.spec.ts` opens
the banded report designer and its print preview, capturing both frames at the 1140×740
desktop size. `mapper.spec.ts`
checks the map the app's own wgpu pipeline renders into the
Viewport's texture (the WebGL2 and WebGPU screenshots are identical, and match the harness),
paints with the mouse, loads a map through `ui.spawn`, generates one on a timer (there are no
threads in the browser), checks that a sideways scroll moves the map right, and checks that
frames keep coming while the water animates and stop when it stops. The scrolled screenshot is
taken before the animation starts (the water shader's time uniform would otherwise make it
depend on when the animation stopped) and the stop check waits for a quiet half-second window.
Each test waits for frames with the `data-bevel-frames` counter that bevel keeps on its canvas,
clicks with real browser input, compares screenshots, and fails on any console error. The GPU
backend each browser used is attached to the test as an annotation.

The examples that show XP and Vista (`gallery`, `explorer`, `appearance`, `ide`,
`workbench`, `datadesk`, `imagedit`, `helpview`, `writepad`, `resedit`, `spy`, `notebook`, `setup`, `mail`, `reports`) enable
the `theme-xp` and `theme-vista` features in their own `Cargo.toml`;
bevel's default feature set stays Classic-only. They set no fonts: bevel's default
`bundled-fonts` feature embeds the free faces of the compiled-in themes for desktop and
browser alike.

Without a GPU (CI runners have none):

- Chromium's WebGL2 runs on SwiftShader, its CPU implementation.
- The WebGPU project always uses SwiftShader (see `playwright.config.ts`), so it renders the
  same with and without a GPU.

Firefox isn't tested: without a GPU it has no WebGL at all. Check it by hand with
`cargo xtask web --serve` when the web platform code changes, including the canvas backing
store at 2× and a fractional browser zoom.

## 4. Your Windows and macOS machines

`cargo xtask remote <host> -- <command>` copies the working tree (tracked and new files, not
ignored ones) to a `bevel` directory in the remote home folder over SSH, runs the command there, and streams its
output back. `--fetch <path>` copies files back into `target/remote/<host>/` afterwards.

Programs started over SSH can't open windows on macOS or Windows: they aren't part of the
logged-in desktop session. `cargo xtask gui-run -- <command>` runs a command inside that
session (as a temporary app bundle through LaunchServices on macOS, as an interactive
scheduled task on Windows), waits for it, and prints its output. Someone must be logged in
at the machine, and it must not be locked if you want to watch.

### Real windows and OS input: `desktop-test`

```sh
cargo xtask remote mac --fetch target/desktop-drive -- cargo xtask desktop-test
cargo xtask remote win --fetch target/desktop-drive -- cargo xtask desktop-test
```

The counterpart of `linux-ui` for Windows and macOS. It builds `tools/desktop-drive` and runs
it inside the desktop session. The helper moves the real pointer, so don't use the machine
while it runs (a few seconds per test):

- `window`: `smoke-app` (`tools/smoke-app`). Clicks Increment three times, drags the caption, drags the bottom-right
  corner, maximizes, restores, closes, then minimizes a second instance. It checks each step
  through the app's log and the window's position and size as the OS reports them.
- `popup`: the popup spike. Opens the popup, checks that it hangs from the button and
  extends outside the parent, clicks inside it outside the parent, and closes it.
- `keys`: the gallery, with the OS keyboard (the same steps as on Linux). Copy and Paste go
  through the system clipboard: Command+C and Command+V on macOS. Text is typed as Unicode
  input (`KEYEVENTF_UNICODE` on Windows).
- `themes`: the gallery's View → Theme submenu with the OS keyboard: XP Luna Blue, its Luna
  Olive Green scheme, Vista Aero Basic, and back to Classic. Each step is checked through the
  `gallery] Theme: …` status line the gallery logs. `themes-classic.png` is captured before
  any key input (the Alt-driven menu walk would correctly leave `KeyboardCues::WhenUsed`
  underlines on). On macOS the screenshot helper converts the captured `CGImage` to sRGB
  before reading its bytes, so `themes-classic.png` matches the Linux and browser captures
  instead of carrying the display's P3-encoded values.
- `explorer`: the explorer example. Opens the address box's list and checks that it is a
  separate window, picks a row, opens a context menu and checks that it extends below the
  window, then opens the modal Options dialog from the keyboard and checks that a click on
  the main window does nothing until Esc closes the dialog.
- `mapper`: the mapper example, with the same steps as on Linux: Canvas and Viewport input
  with the left and right buttons and both wheels (tilted right, the horizontal one must
  come out positive), the zoom track bar, background generation, the animation, and a
  prompt exit.
- `dock`: the ide example. Opens View → Float Active Pane, checks that a second native
  window appears and is smaller than the main one, double-clicks the floating title bar to
  re-dock, then clicks the active left pane's pin and hovers the auto-hide tab. Screenshots
  `dock-start`, `dock-floating`, `dock-autohide` and `dock-flyout` go to
  `target/desktop-drive/`. The pin is clicked at the rectangle the ide logs under
  `BEVEL_DOCK_PIN=1` (desktop-drive sets it), so the step follows the real layout, caption
  metrics, theme and scale factor instead of a hard-coded point. The window is activated on
  its caption rather than the status bar: a 1040×760 IDE window on a 1396×799 screen has its
  bottom below the display, so a status-bar click would land off-screen. Every click and
  hover the case computes is checked against the monitor, and an off-screen point fails with
  the point and monitor instead of timing out. The floating pane is a native **owned
  top-level** window (on Windows `with_owner_window`, not a `WS_CHILD` window, which would be
  clipped to the main window and invisible to top-level enumeration). If the second window
  is not found, the error lists the app's windows that enumeration did see (title, rect,
  minimized) and names the child/tool-window cases it cannot see.

Screenshots land in `target/desktop-drive/` (fetched into `target/remote/<host>/`). Run one
mode with its name, for example `cargo xtask remote mac --fetch target/desktop-drive -- cargo
xtask desktop-test themes`.

On macOS the helper needs the **Accessibility** (input) and **Screen Recording** (window list
and screenshots) permissions. macOS ties them to the program's signature, so
`desktop-test` signs the helper with a stable, self-signed identity
(`tools/desktop-drive/macos-sign.sh`, kept in its own keychain,
`~/Library/Keychains/bevel-test.keychain-db`). The helper also relaunches itself as its own
"responsible process", so macOS checks the helper rather than whatever started it. Approve
`desktop-drive` once in System Settings → Privacy & Security under both permissions; rebuilds
keep the approval.

### Recipes

```sh
# Unit and snapshot tests (no windows needed).
cargo xtask remote mac -- cargo test --workspace
cargo xtask remote win --fetch crates/bevel/tests/snapshots -- cargo test --workspace

# Startup, memory and idle CPU, and sizes (docs/performance.md).
cargo xtask remote mac -- cargo xtask gui-run -- cargo xtask measure
cargo xtask remote win -- cargo xtask size --no-web
cargo xtask remote mac -- cargo xtask gui-run -- cargo xtask measure --example gallery,appearance
cargo xtask remote win -- cargo xtask gui-run -- cargo xtask measure --example gallery,appearance

# Theme switching with real OS input on both machines.
cargo xtask remote mac --fetch target/desktop-drive -- cargo xtask desktop-test themes
cargo xtask remote win --fetch target/desktop-drive -- cargo xtask desktop-test themes

# Floating dock windows, re-docking and the auto-hide flyout on real windows.
cargo xtask remote mac --fetch target/desktop-drive -- cargo xtask desktop-test dock
cargo xtask remote win --fetch target/desktop-drive -- cargo xtask desktop-test dock

# First-frame screenshots of real windows.
cargo xtask remote mac --fetch target/shots -- \
    cargo xtask gui-run --env BEVEL_SCREENSHOT=target/shots -- cargo run -p smoke-app
```

`BEVEL_SSH` overrides the ssh command, for example `BEVEL_SSH="ssh -F ./ssh_config"`.

### Diagnosing `gui-run` and `desktop-test`

Every `gui-run` logs to its own directory, `target/gui-run/run-<pid>/`, with `output.log`
(the command's stdout and stderr, plus the launcher's own diagnostics) and `exit-code`. A
fresh directory per run means a nested `cargo xtask gui-run -- cargo xtask desktop-test …`
does not overwrite the outer run's launcher script while a shell is reading it; without it
that race appears as a bare `127` on macOS and as cmd's `3` (ERROR_PATH_NOT_FOUND) on Windows.
Nesting works, but it is unnecessary: `desktop-test` and `measure` already start their
commands in the desktop session.

`gui-run` prints the log path before it starts, streams the log, and its error names the
platform meaning of common exit codes:

| Code | Where | Meaning |
| ---: | --- | --- |
| 1 | any | The command failed; the log has its own message (desktop-drive prints `FAIL: …`) |
| 3 | Windows | `ERROR_PATH_NOT_FOUND`: cmd could not find the program path. The build may be gone, a drive the task cannot see, or a stale task definition |
| 101 | any | A Rust panic |
| 126 / 127 | macOS, Linux | The command exists but cannot run / was not found. The launcher could not start it |
| 129–192 | macOS, Linux | Probably killed by signal (code − 128) |
| 9009 | Windows | cmd could not find the command |

Both launchers write `running` to `exit-code` before starting the command, so a task that
never ran is distinct from one that is still working. If neither file gets anything within
15 s (Windows) or 30 s (macOS), `gui-run` reports that the desktop session did not start the
command and why it could not.

On **Windows** an interactive (`/it`) scheduled task needs a logged-on, unlocked session.
The only session may be an RDP connection that has been idle for hours; that still counts as
`Active` in `query user`, but the desktop can be locked (input goes to the secure desktop)
or the connection dropped. `gui-run` refuses to start when `query user` says nobody is
logged on, warns when the only session is `Disc`, and on failure prints the task's
`Status`, `Last Run Time`, `Last Result`, `Task To Run` and `Logon Mode`. The interesting
`Last Result` values are `0x41303` (never ran: no interactive logon), `0x800704dd` (the
account is not logged on), `0x80070002` (the action path is wrong), `0x8007010b` (the task's
`Start in` is wrong), `0x80070005` (access denied) and `0x80070569` (no log-on-as-batch-job
right). Remedy: reconnect the RDP session and unlock it, log on at the console, or, from an
elevated prompt, move the session to the console with `tscon <id> /dest:console`. Also check
`schtasks /query /tn bevel-gui-run-<pid> /v /fo LIST` while it exists; `gui-run` deletes the
task when the run ends.

On **macOS** the launcher script (`run-<pid>/BevelGuiRun.app/Contents/MacOS/run`) sends
its own stdout and stderr to `output.log` too. A failed `cd`, a shell error after the command
returns, or a missing executable therefore has a message next to its exit code instead of a
bare `127`. If no app starts at all, LaunchServices could not open the bundle: someone must
be logged in, the screen must be unlocked for input and screenshots, and both privacy
permissions must be granted (see above). `desktop-drive`'s own failure paths (`FAIL: …`
panics, the relaunch wrapper) also write to the log; a signal death is named.

The IDE example logs every handled message at debug; the explicit lines the tests read
(`Pane floated`, `dock pane …`, `dock pin …`) stay at info. The gutter's layout-driven
`EditorScrolled` sync therefore does not flood the `desktop-test` log, which runs at info
unless `RUST_LOG` says otherwise.

### One-time setup

On **both** machines: install Rust with rustup (on Windows, with the Visual Studio C++ Build
Tools it asks for) and Git. Then:

**macOS**

1. System Settings → General → Sharing → turn on **Remote Login**. Allow your user.
2. From the Linux machine: `ssh-copy-id <user>@<mac-host>` (or append your public key to
   `~/.ssh/authorized_keys` on the Mac).
3. The first `desktop-test` asks for the Accessibility and Screen Recording permissions for
   `desktop-drive` (see above); allow both.

**Windows** (PowerShell as Administrator)

```powershell
Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0
Set-Service sshd -StartupType Automatic; Start-Service sshd
```

Then put your public key in `%USERPROFILE%\.ssh\authorized_keys`. If your account is an
administrator, OpenSSH reads `C:\ProgramData\ssh\administrators_authorized_keys` instead; that
file must be readable only by Administrators and SYSTEM:

```powershell
icacls C:\ProgramData\ssh\administrators_authorized_keys /inheritance:r /grant "Administrators:F" /grant "SYSTEM:F"
```

Keep the default shell (`cmd.exe`).

**On the Linux machine**, add both to `~/.ssh/config` so the short names work:

```text
Host mac
    HostName <mac-host>
    User <user>
Host win
    HostName <win-host>
    User <user>
```

Use your own user name and host names in place of `<user>`, `<mac-host>` and `<win-host>`.
Check with `ssh mac true` and `ssh win ver`.

## 5. Reference VMs (Windows XP and Vista)

The XP and Vista themes are measured against the real operating systems. `cargo xtask vm`
creates local QEMU/KVM guests, boots the owner's own installation ISO, takes lossless
screenshots of the guest framebuffer, and scripts pointer and keyboard input so a reference
state (a hover, a pressed button, an open menu) can be reproduced. This is a measurement source,
not a fifth CI layer: it needs the owner's Windows ISOs and is never run in CI. Theme
measurements and method are described in `docs/themes.md`; appearance parity is in
`docs/parity.md`.

bevel never downloads Windows and never asks for or stores a product key. The installation ISO
path is recorded only in `target/vm/<guest>/config`, which is inside the git-ignored `target/`.
Screenshots belong in `target/reference/{xp,vista}/` and are never committed: they are
Microsoft's pixels, and the original-art rule allows them for measurement only.

Requirements: Linux with KVM (`/dev/kvm`), `qemu-desktop` (`qemu-system-i386`, `qemu-img`), and
your own **Windows XP SP3** and/or **Windows Vista SP2 32-bit** ISO. `vm driver` also needs
`unzip` (or `bsdtar`) and `curl`. The VM directory defaults to `target/vm/`; `BEVEL_VM_DIR`
overrides it (useful for a scratch run, or for VMs kept outside the repository).

### Creating and installing

```sh
# XP (16 GB sparse qcow2)
cargo xtask vm create xp --iso /path/to/windows-xp.iso
cargo xtask vm start xp --install

# Vista (40 GB sparse qcow2)
cargo xtask vm create vista --iso /path/to/windows-vista.iso
cargo xtask vm start vista --install

# At the "Press any key to boot from CD..." prompt, press a key in the QEMU window.
# Install normally: the disk is IDE, so XP and Vista need no driver during setup.
# When the guest has finished installing and rebooting:
cargo xtask vm stop xp        # or `vista`
```

`vm start` returns as soon as QEMU's QMP socket is up, not when the guest has booted, so it can
be scripted. Without `--install` the disk boots; `--headless` suppresses the window
(`-display none`) for scripted work. The window backend can be overridden with
`BEVEL_VM_DISPLAY=sdl`; `gtk` is the default.

The defaults are deliberately conservative for these guests: `-machine pc`, an IDE disk, RTC in
localtime, `-enable-kvm`, 2 vCPUs, and XP 1 GB / Vista 2 GB of RAM. Networking is **off** by
default (`-nic none`); `--net` adds user-mode networking with an in-box `rtl8139` adapter if a
guest ever needs it. A USB tablet provides absolute pointer coordinates, so QMP can move the
pointer to an exact guest pixel.

`vm stop` sends the ACPI power button (`system_powerdown`) and waits up to `--timeout` seconds
(60 by default), then sends QMP `quit`. Quit is like pulling the plug, so only use a short
timeout during installation or when the guest is hung. XP and Vista may show a shutdown dialog
instead of powering off when the power button is pressed; answer it in the guest, or let the
timeout fall through to `quit` (the qcow2 survives a hard power-off, and these reference VMs are
read-mostly):

```sh
cargo xtask vm stop xp --timeout 1
```

### Display adapter and the one-time driver step

Both guests use QEMU's **QXL** adapter (`-vga qxl`) together with the **SPICE QXL XPDM driver**.
That is the only combination here that gives true 32-bit color at 96 DPI on both XP and Vista:

| Adapter | XP | Vista | Verdict |
| --- | --- | --- | --- |
| `std` (Bochs VBE) | in-box Standard VGA, 640×480×4-bit (no native Bochs driver) | in-box Standard VGA, 4-bit | QEMU documents VBE 2.0, but XP/Vista have no in-box Bochs driver; 32-bit needs a third-party VBE driver, so not used |
| `cirrus` | in-box Cirrus driver, 24-bit at 1024×768 (4 MiB VRAM); `--vga cirrus` | XP is the last Windows with an in-box Cirrus driver | good XP no-driver fallback, but not for Vista and limited to 1024×768; QXL gives 32-bit at larger modes for both |
| `vmware` | needs the VMware SVGA driver | needs the VMware SVGA driver | driver is not in the box; not used |
| `qxl` | QXL VGA mode until the driver, then 32-bit; default (`--vga qxl`) | same | **used**; one pinned driver for both guests, 32-bit at 1024×768 and larger |

Before the driver is installed QXL runs in its VGA-compatible mode with the in-box Standard VGA
driver. That is enough to install Windows but not for references. After the driver, set a
32-bit mode. On Vista the XPDM driver also has the side effect we want: without a WDDM driver
there is no DWM, so Vista runs **Windows Vista Basic** automatically. Do not install a WDDM QXL
driver (qxldod): it would enable Aero Glass instead of the Basic theme.

The driver is the **archived QXL 0.1-21 XPDM package**, not the current guest-tools installer.
The official `qxl/` download index stops publishing `qxl_xp_x86.zip` after `qxl-0.1-21`:
`qxl-0.1-24` has only the Win7/8 zips and an MSI, and the current guest-tools installer and
stable virtio-win ISO are not a stable source for pre-Win7 drivers. The pinned archive is the
last official XP x86 build, and its INF also has a Vista x86 section:

| Item | Value |
| --- | --- |
| URL | `https://www.spice-space.org/download/windows/qxl/qxl-0.1-21/qxl_xp_x86.zip` |
| SHA-256 | `5c0be47dc955da42a07c07d8e413b8d37203391d1a39944b247975fa84c71d2c` |
| Contents | `xp/x86/qxl.inf`, `qxl.sys` (PE32 i386), `qxldd.dll` (PE32 i386), `qxl.cat` (WHQL-signed) |
| INF | `DriverVer = 07/17/2013,5.1.0.10018`; `[q.NTx86]` (XP) and `[q.NTx86.6.0]` (Vista); `DefaultSettings.BitsPerPel = 32` |

`vm driver <xp|vista>` downloads that URL, verifies the SHA-256, extracts the INF/SYS/DLL/CAT
flat into `target/vm/drivers/<guest>/`, and checks that the INF has the right guest section.
Only the pinned spice-space.org URL is used (there is no `--url` override), so the hash always
matches the bytes that were inspected.

**Windows XP, after installing the OS:**

```sh
cargo xtask vm stop xp
cargo xtask vm driver xp
cargo xtask vm start xp --share target/vm/drivers/xp
# In Windows: Device Manager -> Display adapters -> the VGA device ->
# Update Driver Software -> Browse my computer -> the extra disk
# (usually D: or E:) -> Next; reboot.
cargo xtask vm stop xp
```

**Windows Vista, after installing the OS:**

```sh
cargo xtask vm stop vista
cargo xtask vm driver vista
cargo xtask vm start vista --share target/vm/drivers/vista
# Same Device Manager steps; reboot.
cargo xtask vm stop vista
```

The shared directory is writable (QEMU's vvfat exposes it as a normal FAT disk), so Windows may
create its usual metadata folders there; keep it to the default `target/vm/drivers/<guest>/`.
`--cdrom <iso>` still attaches any driver CD you already have as a second CD.

**XP without a driver: Cirrus.** For a quick XP reference that needs no driver install,
`--vga cirrus` uses QEMU's Cirrus GD5446 and XP's in-box Cirrus driver:

```sh
cargo xtask vm start xp --vga cirrus
```

It gives an 8-bit-per-channel mode (24-bit, or 32-bit if the driver offers it) at 1024×768 with
4 MiB of VRAM. It is an XP-only fallback — XP is the last Windows with an in-box Cirrus driver —
and QXL remains the default because it gives 32-bit color at larger modes and works for Vista
too. Select the `True Color (24 bit)` or `True Color (32 bit)` mode in Display Properties when
using it.

### Recommended guest settings for references

**Windows XP**

- Display Properties → Settings: **1024×768** (or larger), **Highest (32-bit)** color,
  **96 DPI** (Normal size). QXL offers larger modes after the driver is installed. With
  `--vga cirrus`, choose **True Color (24 bit)** (or 32-bit if offered) instead; both have
  8 bits per channel and are therefore exact for gradients.
- Appearance → Effects → "Use the following method to smooth edges of screen fonts": XP ships
  with **ClearType off** and **Standard** smoothing selected, so no change is needed for Luna
  references. To match bevel's 1-bit hinted XP strikes exactly, uncheck "Smooth edges of screen
  fonts"; real XP's 8 pt Tahoma mostly uses embedded bitmaps and is already 1-bit.
- Theme: Windows XP style, **Blue** by default. For Olive or Silver, use Display Properties →
  Appearance → Windows and buttons: **Windows XP style**, then Color scheme: **Olive Green** or
  **Silver**, and Apply.
- Leave the rest of the appearance defaults alone (taskbar, Start menu, window metrics).

**Windows Vista**

- With the XPDM QXL driver, Vista uses **Windows Vista Basic** automatically. Personalize →
  Window Color and Appearance should offer Basic/Standard/Classic, not Aero Glass.
- **1024×768** or larger, **32-bit**, **96 DPI** (default).
- Vista enables **ClearType** by default; leave it on to match bevel's 8-bit Vista strikes.
- Use the default Aero Basic color scheme: only that scheme is defined, and Vista Basic has no
  alternatives.

### Windows Classic style references

The XP guest also produced a `target/reference/vm/xp-classic/` set: captures 01–32 there were
taken with Appearance → Windows and buttons → **Windows Classic style** and the XP **Windows
Standard** color scheme (d4d0c8 face, 0a246a→a6caf0 caption), and 33–35 with the **Windows
Classic** color scheme (c0c0c0, 000080→1084d0). They were made exactly like the Luna set
(`vm shot`, 800×600, 32-bit QXL) and are measurement-only, untracked and never committed; the
set's `INDEX.md` records the window rectangles. bevel's scheme files use the same names and
colors, so `setup_classic_vm` takes the capture's scheme name directly. The `lookalike` test's
`classic-NN-*` cases read them.

### Screenshots and scripted input

`vm shot` uses QMP `screendump` with `format: png`, which is a lossless 8-bit-per-channel
screenshot of the guest framebuffer (QEMU's PNG is 8-bit RGB; the guest's 32-bit mode is what
matters for color). On QEMU versions without PNG screendump it falls back to QEMU's P6 PPM and
converts it with a small built-in encoder. The screenshot is the framebuffer, not the scaled GTK
window, so window scaling cannot blur it.

```sh
cargo xtask vm input xp move 540 300        # guest pixels; 0..32767 tablet mapping
cargo xtask vm input xp click left
cargo xtask vm shot xp target/reference/xp/start-menu.png
cargo xtask vm input xp key esc
```

`move` probes the current guest resolution with a temporary screendump, so coordinates are
guest pixels at whatever mode the guest is in. `key` takes QMP key names or one character
(`key alt f4`, `key ctrl c`, `key enter`). `type` assumes a **US keyboard layout** and needs the
text quoted if it contains spaces. Actions can be chained in one command
(`move 100 200 click left`). Input goes to the guest asynchronously: add `sleep` between steps
when a menu animates.

Keep an untracked `target/reference/INDEX.md` beside the images saying what each shot covers
(Start menu, Display Properties, Explorer, Notepad, a message box, …). Then compare the
theme's output with those images side by side; the images themselves stay out of git.

### The exclusive session lock

The XP and Vista guests are shared, so only one capture session may drive them at a time. Every
command that changes guest state or sends input — `create`, `start`, `shot`, `input`, `stop`,
`suspend` and `driver` (it writes the shared driver directory) — requires the exclusive session
lock. Read-only commands (`help`, `status`, `list`, `lock-status`) do not. The lock is
`<VM dir>/session.lock`, created atomically in the VM root (not per guest), and records the
owner, the UTC time it was taken and the host.

```sh
BEVEL_VM_DIR=/path/to/bevel-vms cargo xtask vm lock <owner> --wait 1800
BEVEL_VM_DIR=/path/to/bevel-vms BEVEL_VM_OWNER=<owner> cargo xtask vm start xp
# ... vm shot / vm input ...
# restore the guest to how you found it (below)
BEVEL_VM_DIR=/path/to/bevel-vms BEVEL_VM_OWNER=<owner> cargo xtask vm suspend xp
BEVEL_VM_DIR=/path/to/bevel-vms cargo xtask vm unlock <owner>
```

`lock <owner> [--wait <secs>]` waits for the holder for up to `--wait` seconds (default 0) and
then fails with the holder's name, host and when it was taken. `lock-status` prints the holder
or `free`. `unlock <owner>` releases it only if the owner matches; `unlock <owner> --force`
releases any holder and prints a warning. A lock older than two hours is reported as **stale**,
but it is never broken automatically: break it with `lock <owner> --force` (stale locks only)
or `unlock <owner> --force`.

The mutating commands read the owner from `BEVEL_VM_OWNER` and refuse unless it matches the
holder. The shorthand for a whole session is:

```sh
cargo xtask vm session <owner> -- cargo xtask vm shot xp target/reference/xp/start-menu.png
```

`vm session` takes the lock, sets `BEVEL_VM_OWNER=<owner>` for the child, and releases the lock
when the command exits, including on an error. Ctrl+C kills the process before a destructor
runs, so after a hard interrupt check `lock-status` and `unlock <owner>` if needed.

A run must restore the guest before it suspends and unlocks: close every window it opened and
put the scheme back to the default (XP Luna Blue / Vista Basic). The next agent must find the
desktop it would have found at the start, not the previous agent's capture state.

### Suspend and resume

A reference session leaves the guest's desktop open, so the VMs are suspended instead of shut
down. `vm suspend` saves the whole machine — CPU, RAM and devices — into an internal qcow2
snapshot and quits QEMU: the guest then uses no CPU or RAM, and `vm start` restores the exact
desktop instead of a fresh boot.

```sh
cargo xtask vm start xp       # resumes a suspended guest, otherwise boots normally
cargo xtask vm shot xp target/reference/xp/start-menu.png
cargo xtask vm input xp key esc
cargo xtask vm suspend xp     # save the desktop and exit QEMU
```

`vm suspend` pauses the guest (QMP `stop`), ejects removable media (the CD-ROM and floppy;
`savevm` cannot include a writable removable drive), deletes the previous `bevel-suspend`
snapshot, writes the new one (QMP `savevm bevel-suspend` into `disk.qcow2`), quits QEMU and
waits for its pid to exit. It then writes `suspended` into the VM directory. A failed save
resumes the guest before returning the QEMU error, so a failed suspend never leaves the guest
paused; a `--share` vvfat disk is a writable raw drive and cannot be part of a saved state, so
suspend without `--share`. Suspending a guest that is not running prints that it is already
suspended (marker present) or not running, and succeeds either way.

`vm start` detects the marker and adds `-loadvm bevel-suspend` to the same command line. It
also reuses the device model recorded at suspend time — VGA adapter, installer/driver CD slots,
`--share` and `--net` — because a saved state only loads into the device model it was saved
with; rather than trusting its own defaults, `vm suspend` records that model from the running
QEMU's command line, so it also works for a guest started by an earlier `vm start`. `--fresh`
ignores and discards the state and boots normally, and `vm stop` on a suspended guest does the
same (with a message). After a successful resume the marker and the snapshot are deleted, so
the next `vm start` boots normally and the qcow2 does not grow per cycle; the same tag is
overwritten on every suspend, so repeated suspensions never accumulate snapshots. Media that
no longer exists at resume time (a deleted ISO or share directory) becomes an empty device of
the same kind instead of failing to start.

The state is a KVM/device-model state, not a portable image: it loads on the same host with the
same QEMU version. If a resume fails after a QEMU upgrade, `cargo xtask vm start <vm> --fresh`
boots normally from the disk as the suspended guest left it. `vm start` waits about a second
after a resume, so `vm shot` and `vm input` immediately afterwards see the repainted desktop.

Agents capturing references must follow the whole session workflow: take the session lock →
`cargo xtask vm start <vm>` → capture with `vm shot`/`vm input` → restore the guest to how they
found it (close every window they opened, put the scheme back to the default Luna Blue / Vista
Basic) → `cargo xtask vm suspend <vm>` → `cargo xtask vm unlock <owner>`. Never leave a guest
running or modified, and never unlock before the guest is suspended and restored. When the VMs
live outside the repository, set `BEVEL_VM_DIR`, e.g.
`BEVEL_VM_DIR=/path/to/bevel-vms cargo xtask vm suspend xp`; `cargo xtask vm …` works the same
way with it set.
