# Contributing

bevel is an early-stage Rust GUI library. Issues and pull requests are welcome; discuss a
large change before writing it.

## Build

```sh
cargo run -p hello                   # run an example natively
cargo xtask web --serve              # build for the browser and serve on http://127.0.0.1:8080/
```

Browser builds need the `wasm32-unknown-unknown` target and optionally binaryen's `wasm-opt`
(or set `WASM_OPT` to its path). See [README.md](README.md) for the requirements and the full
example list.

## Test

```sh
cargo test --workspace --locked
cargo test -p bevel --all-features --locked
cargo test -p atlas-gen
cargo run -p atlas-gen -- all --check
cargo xtask check-links
```

[testing.md](docs/testing.md) describes the snapshot harness, the Linux desktop smoke tests
(`cargo xtask linux-ui`), the browser tests (`cargo xtask web-test`), desktop tests on real
Windows and macOS machines, and the reference VMs. Performance checks are in
[performance.md](docs/performance.md).

## Rules

- Keep the architecture: a retained widget tree, typed `Handle<W>` handles, app-defined
  messages handled in `update`, and no `Rc<RefCell<…>>` in app code.
- Programmatic setters stay silent; only user actions send messages.
- Redraw only on input, a property or theme change, a timer or an explicit request. Idle CPU
  must stay at 0%.
- Draw all theme art from original primitives in `atlas.ron`; reference screenshots supply
  measurements only, never copied pixels. Do not add Microsoft or Borland artwork.
- Keep dependencies minimal and avoid `unsafe` code (the workspace denies it).
- Use `cargo fmt`, pass `cargo clippy --workspace --all-targets --locked -- -D warnings`, and
  keep release and wasm builds warning-free.
- Snapshots are committed PNGs. After an intentional visual change, regenerate them with
  `BEVEL_UPDATE_SNAPSHOTS=1`, inspect the new images, and commit them.
- Use American spelling in documentation and comments.
- Link other projects at a pinned commit, and keep relative links between Markdown files
  valid (`cargo xtask check-links`).
- Record design decisions in [DESIGN.md](DESIGN.md) and theme measurements in
  [docs/themes.md](docs/themes.md); update [docs/performance.md](docs/performance.md) when
  performance or size changes.

## Proposing a change

1. Open an issue or start a discussion describing the behavior or appearance you want and
   which Win32/VCL control or rule it follows.
2. Add or update tests: a harness test or snapshot, a behavior rule in
   [docs/behavior.md](docs/behavior.md) when keyboard, mouse or focus behavior changes, and a
   browser or desktop test when platform code changes.
3. Run the checks in `AGENTS.md` ("Before you finish a change").
4. Commit with a short, imperative, sentence-case subject. Do not push to `master`; open a
   pull request or send a patch.
