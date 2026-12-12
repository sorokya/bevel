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
harness.assert_snapshot("after_click");   // tests/snapshots/after_click.png
```

- A snapshot that differs (by more than ±2 per channel, which allows for GPUs interpolating
  gradients differently) fails the test and leaves `<name>.new.png` next to the snapshot.
- `BEVEL_UPDATE_SNAPSHOTS=1 cargo test` writes new and changed snapshots. Look at them before
  committing.
- Without a GPU, wgpu uses a software adapter: lavapipe on Linux (`mesa-vulkan-drivers`),
  WARP on Windows. The same snapshots pass on an Intel GPU and on lavapipe.

Tests: `crates/bevel/tests/harness.rs`, and the counter test in `examples/hello`.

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

| Desktop | Display | Window manager | Input | Screenshot |
| --- | --- | --- | --- | --- |
| X11 | Xvfb | Openbox | xdotool (XTEST) | ImageMagick `import` |
| Wayland | sway, headless backend | sway | `tools/wl-input`: a persistent wlroots virtual pointer | grim |

Screenshots and logs land in `target/linux-ui/`. The first run compiles everything inside the
container; the `bevel-cargo` and `bevel-target` Docker volumes cache it after that.

## 3. Browsers (Playwright)

```sh
cargo xtask web-test            # `--update` to accept new screenshots
```

Installs Playwright and its browsers on first use (`tests/web/node_modules`), builds the hello
example for the web, serves it, and runs `tests/web/hello.spec.ts` in two projects: Chromium
(WebGL2) and Chromium with WebGPU enabled. Each test waits for frames with
the `data-bevel-frames` counter that bevel keeps on its canvas, clicks with real browser
input, compares screenshots, and fails on any console error. The GPU backend each browser
used is attached to the test as an annotation.

Without a GPU (CI runners have none):

- Chromium's WebGL2 runs on SwiftShader, its CPU implementation.
- The WebGPU project always uses SwiftShader (see `playwright.config.ts`), so it renders the
  same with and without a GPU.

Firefox isn't tested: without a GPU it has no WebGL at all. Check it by hand with
`cargo xtask web --serve` when the web platform code changes.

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

Screenshots land in `target/desktop-drive/` (fetched into `target/remote/<host>/`).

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
