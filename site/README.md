# bevel website

The static page published at https://sorokya.github.io/bevel. Plain HTML, CSS and
JavaScript; no frameworks, no CDN and no outside requests.

Run these from the repository root (through the local build script when working on the
shared computer):

```sh
cargo xtask site capture             # render every picture into site/media/ (1x and 2x)
cargo xtask site build               # build target/site/ (wasm, guide, pages, fonts, media)
cargo xtask site check               # check links, guide, sizes, unused files and wasm loads
cargo xtask site serve [--port 8080] # serve target/site/ locally
cargo xtask site publish             # build and write one commit on local gh-pages (never pushes)
```

`site/` holds the page templates (`index.html`, `examples.html`, `example.html`), `style.css`,
`site.js`, the guide theme (`guide.css`, `guide.js`), `img/` (EO Studio's published
screenshot and the favicon) and the generated `media/` captures. `site/media/` is written only
by `site capture`: every picture is rendered from an example through bevel's headless test
harness at 1x and 2x (`<name>.png`, `<name>@2x.png`), with a virtual clock and no caret blink,
so the files are deterministic. Example captures are cut to the active window, and each also
writes a 280×180 top-left cut-out under `media/index/<example>.png` for the examples index.
Do not paint or edit captures by hand; rerun capture.

`site build` needs `mdbook` (on `PATH` or `MDBOOK`), `wasm-opt` from binaryen (on `PATH` or
`WASM_OPT`), the `wasm32-unknown-unknown` Rust target and the release dependencies. It builds
every real example with the `wasm-release` profile and `wasm-opt -Oz`, compiles `docs/book`
with mdBook, generates the pixel web font from `crates/bevel-fonts/fonts/bevel-classic-sans.bvf`,
and substitutes the hello source and real program sizes into the pages.

`site check` inspects `target/site`: every local link (guide pages included), picture
dimensions and `srcset` pairs, no external resource loads, every program's wasm and JS files
and their byte sizes, the guide's header/link back, and unused files under `media/`, `img/` and
`program/`.

Publishing: enable GitHub Pages once in the repository settings (branch `gh-pages`, folder
`/`), then run `cargo xtask site publish` followed by `git push origin gh-pages`. The command
never pushes itself. The generated site is at `target/site`; `publish` commits that folder as
one root commit on `refs/heads/gh-pages`.

For the browser review, start `cargo xtask site serve --port 8093`, then run
`node site/tools/check-browser.mjs` from the repository root (it imports Playwright from
`tests/web/node_modules`). Its screenshots land in `target/review/`.
