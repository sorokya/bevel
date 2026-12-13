# Testing

bevel is tested in four layers, from cheapest to most realistic (DESIGN.md §16).

| Layer | Command | Runs on | What it proves |
| --- | --- | --- | --- |
| In-process harness | `cargo test` | anywhere with a GPU or software adapter | widgets, input routing, painting (snapshots) |
| Linux desktops | `cargo xtask linux-ui` | Docker | real windows and OS-level input on X11 and Wayland |
| Browsers | `cargo xtask web-test` | Node + Playwright | the WASM build in Chromium (WebGL2, WebGPU) |
| Physical machines | `cargo xtask remote` | your Windows and macOS machines over SSH | everything above on the real OS, plus `desktop-test`: real windows and OS input |

CI runs the first three on every push.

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
frame and menu snapshots for every scheme at 1× plus a 2× set, and the theme-switch tests:
Classic → XP → Vista → XP → Classic compared with a fresh harness, scheme changes, a scheme
loaded from RON, and missing parts/roles), `part_coverage.rs` (records every part name the
widgets request through `testing::record_requests` and fails if XP or Vista lacks one), and the
tests in `examples/hello`, `examples/gallery`, `examples/explorer` and `examples/appearance`.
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

The gallery, explorer and appearance examples enable the theme features themselves and load
the strikes from `assets/fonts/` on desktop (their READMEs list the paths); their snapshots
include the XP and Vista frames and the switch back to Classic.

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

A release-mode timing test measures the one-off theme costs (decode, first recolored upload,
and an edited scheme's recolor/upload); it is ignored by default:

```sh
cargo test --release -p bevel --all-features \
    theme::recolor::tests::time_builtin_theme_load_and_scheme_switch -- --ignored --nocapture
```

Snapshots are the same on every platform. Shortcuts use Command on macOS, so tests that
press them pick the modifier per platform.

## 2. Linux desktops in Docker

```sh
cargo xtask linux-ui            # both; or `x11` / `wayland`
```

Builds the image in `tools/linux-ui/` (Ubuntu 24.04, Mesa's software Vulkan) and runs
`tools/linux-ui/smoke.sh` in it. For each desktop it runs the hello example as native windows
and:

1. clicks Increment three times with OS-level input and checks that three messages reached
   `update` (the app logs them with `RUST_LOG=bevel::dev=debug`);
2. drags the caption and checks that the window manager moved the window;
3. saves a screenshot;
4. clicks the close button and checks that the app exits.

Then it runs the gallery example and drives it with the OS keyboard: an accelerator, typing,
Copy and Paste through the desktop's clipboard, Enter, Esc, Space and scheme switching. It
switches the whole theme through View → Theme (XP Luna Blue, its Olive Green scheme, Vista
Aero Basic) and back to Classic, checking each status line the gallery logs. It opens the
gallery's menus with a click, a right click and the keyboard.

Then it runs the explorer example, which logs every message it handles. It opens the address
box's list (a popup window) with a click and picks a row, opens it again from the keyboard
(the Address label's accelerator, Alt+Down, Down, Enter), and opens and cancels the modal
Options dialog from the View menu.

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

Each `wtype` run creates a new virtual keyboard. After sway switches to it, the app never
sees its first key press: sway re-enters the window with that key already held, and winit
treats it as already down. `smoke.sh` therefore starts each run with a throwaway Shift tap,
then waits 100 ms for sway to finish switching keyboards: without the pause a real key was
now and then lost instead. A real keyboard doesn't do this.

`RUST_LOG=bevel::input=trace` logs every key event as winit delivers it.

Screenshots and logs land in `target/linux-ui/`. The first run compiles everything inside the
container; the `bevel-cargo` and `bevel-target` Docker volumes cache it after that.

## 3. Browsers (Playwright)

```sh
cargo xtask web-test            # `--update` to accept new screenshots
```

Installs Playwright and its browsers on first use (`tests/web/node_modules`), builds the hello,
gallery, explorer, mapper and appearance examples for the web, serves them (hello at `/`, the
others at `/gallery/`, `/explorer/`, `/mapper/` and `/appearance/`), and runs
`tests/web/*.spec.ts` in three projects: Chromium (WebGL2), Chromium with WebGPU enabled, and
`chromium-2x`, which runs only `gallery-2x.spec.ts`. That project sets `deviceScaleFactor: 2`
and captures `gallery-2x.png` at device resolution (1080×840 rather than 540×420 CSS pixels) to
cover the 2× browser case from M4 item 13. The canvas's backing store must be
`CSS size × ui_scale` (the web platform derives it itself; Chromium's
`devicePixelContentBoxSize` reports CSS pixels), its CSS size stays `100%`, and
`image-rendering: pixelated` keeps fractional DPRs nearest. The spec checks that sizing and
decodes the committed PNG to assert every 2×2 block is uniform (±2 per channel), so a blurry
1×-canvas upscale fails. A second test opens contexts at DPR 1/1.25/1.5/2 and checks the 125%
1× backing and 150% 2× backing (and that fractional screenshots invent no new colours).
Run just that case with `cargo xtask web-test --project=chromium-2x`.

`gallery.spec.ts` types, copies and pastes through the browser's Clipboard API (the test
grants the clipboard permissions), uses accelerators and Enter, and switches the whole theme
through View → Theme (XP Luna Blue, Luna Olive Green, Vista Aero Basic) and back to Classic,
checking the gallery's console log lines and failing on any console error **or bevel warning**
while the atlas is decoded and recolored (Chromium's WebGL driver adds unrelated `ReadPixels`
performance warnings for screenshots). `explorer.spec.ts` opens a menu and a submenu, the
address box's list, a folder, and a delete confirmation (a modal message box).
`appearance.spec.ts` switches the editor through Classic, XP and Vista and back, screenshots
each theme, and fails on any console error or bevel warning (including atlas decoding).
`mapper.spec.ts` checks the map the app's own wgpu pipeline renders into the
Viewport's texture (the WebGL2 and WebGPU screenshots are identical, and match the harness),
paints with the mouse, loads a map through `ui.spawn`, generates one on a timer (there are no
threads in the browser), checks that a sideways scroll moves the map right, and checks that
frames keep coming while the water animates and stop when it stops. The scrolled screenshot is
taken before the animation starts (the water shader's time uniform would otherwise make it
depend on when the animation stopped) and the stop check waits for a quiet half-second window.
Each test waits for frames with the `data-bevel-frames` counter that bevel keeps on its canvas,
clicks with real browser input, compares screenshots, and fails on any console error. The GPU
backend each browser used is attached to the test as an annotation.

The examples that show XP and Vista (`gallery`, `explorer`, `appearance`) enable the
`theme-xp` and `theme-vista` features in their own `Cargo.toml`; bevel's default feature set
stays Classic-only. They load the `.bvf` strikes from `assets/fonts/` on desktop (see the
examples' READMEs) and embed them with `include_bytes!` for the browser, because the fonts are
not part of the MIT crate. A missing desktop font falls back to MS Sans Serif and is reported
in the status line or the log.

Without a GPU (CI runners have none):

- Chromium's WebGL2 runs on SwiftShader, its CPU implementation.
- The WebGPU project always uses SwiftShader (see `playwright.config.ts`), so it renders the
  same with and without a GPU.

Firefox isn't tested: without a GPU it has no WebGL at all. Check it by hand with
`cargo xtask web --serve` when the web platform code changes, including the canvas backing
store at 2× and a fractional browser zoom.

## 4. Your Windows and macOS machines

`cargo xtask remote <host> -- <command>` copies the working tree (tracked and new files, not
ignored ones) to `~/bevel` on the host over SSH, runs the command there, and streams its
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

- `window`: hello. Clicks Increment three times, drags the caption, drags the bottom-right
  corner, maximizes, restores, closes, then minimizes a second instance. It checks each step
  through the app's log and the window's position and size as the OS reports them.
- `popup`: the popup spike. Opens the popup, checks that it hangs from the button and
  extends outside the parent, clicks inside it outside the parent, and closes it.
- `keys`: the gallery, with the OS keyboard (the same steps as on Linux). Copy and Paste go
  through the system clipboard: Command+C and Command+V on macOS. Text is typed as Unicode
  input (`KEYEVENTF_UNICODE` on Windows).
- `themes`: the gallery's View → Theme submenu with the OS keyboard: XP Luna Blue, its Luna
  Olive Green scheme, Vista Aero Basic, and back to Classic. Each step is checked through the
  `gallery] Theme: …` status line the gallery logs.
- `explorer`: the explorer example. Opens the address box's list and checks that it is a
  separate window, picks a row, opens a context menu and checks that it extends below the
  window, then opens the modal Options dialog from the keyboard and checks that a click on
  the main window does nothing until Esc closes the dialog.
- `mapper`: the mapper example, with the same steps as on Linux: Canvas and Viewport input
  with the left and right buttons and both wheels (tilted right, the horizontal one must
  come out positive), the zoom track bar, background generation, the animation, and a
  prompt exit.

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

# Startup, memory and idle CPU, and sizes (docs/measurements.md).
cargo xtask remote mac -- cargo xtask gui-run -- cargo xtask measure
cargo xtask remote win -- cargo xtask size --no-web
cargo xtask remote mac -- cargo xtask gui-run -- cargo xtask measure --example gallery,appearance
cargo xtask remote win -- cargo xtask gui-run -- cargo xtask measure --example gallery,appearance

# Theme switching with real OS input on both machines (item 16).
cargo xtask remote mac --fetch target/desktop-drive -- cargo xtask desktop-test themes
cargo xtask remote win --fetch target/desktop-drive -- cargo xtask desktop-test themes

# First-frame screenshots of real windows.
cargo xtask remote mac --fetch target/shots -- \
    cargo xtask gui-run --env BEVEL_SCREENSHOT=target/shots -- cargo run -p hello
```

`BEVEL_SSH` overrides the ssh command, for example `BEVEL_SSH="ssh -F ./ssh_config"`.

### One-time setup

On **both** machines: install Rust with rustup (on Windows, with the Visual Studio C++ Build
Tools it asks for) and Git. Then:

**macOS**

1. System Settings → General → Sharing → turn on **Remote Login**. Allow your user.
2. From the Linux machine: `ssh-copy-id you@macbook.local` (or append your public key to
   `~/.ssh/authorized_keys` on the Mac).
3. The first `desktop-test` asks for the Accessibility and Screen Recording permissions for
   `desktop-drive` (see above); allow both.

**Windows** (PowerShell as Administrator)

```powershell
Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0
Set-Service sshd -StartupType Automatic; Start-Service sshd
```

Then put your public key in `C:\Users\<you>\.ssh\authorized_keys`. If your account is an
administrator, OpenSSH reads `C:\ProgramData\ssh\administrators_authorized_keys` instead; that
file must be readable only by Administrators and SYSTEM:

```powershell
icacls C:\ProgramData\ssh\administrators_authorized_keys /inheritance:r /grant "Administrators:F" /grant "SYSTEM:F"
```

Keep the default shell (`cmd.exe`).

**On the Linux machine**, add both to `~/.ssh/config` so the short names work:

```text
Host mac
    HostName macbook.local
    User you
Host win
    HostName windows-laptop.local
    User you
```

Check with `ssh mac true` and `ssh win ver`.
