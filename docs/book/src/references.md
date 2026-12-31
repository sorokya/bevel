# Behaviour and look references

bevel targets "faithful enough that a screenshot passes at a glance" (DESIGN.md §1). The
reference material lives in the repository, not in this book:

- [DESIGN.md](../../../DESIGN.md) — the architecture and the rules: the message model
  (§3), API conventions (§3.5), layout (§4), platforms (§5), rendering and the redraw
  policy (§6), themes (§7), HiDPI (§8), fonts (§9), input (§10), accessibility (§11), and
  the roadmap (§17).
- [docs/behavior.md](../../behavior.md) — the behaviour parity catalogue: the rule book for
  keyboard, mouse and focus behaviour, with each rule's ID, Win32/VCL source, status
  (`pass`, `fixed`, `gap`) and the harness test that checks it. The rules are the acceptance
  criteria for behaviour parity; a difference from a real control is fixed or listed as a
  gap, never left to taste.
- [docs/parity.md](../../parity.md) — the appearance parity matrix: what has been measured
  from the reference captures, what is derived from measured neighbours or the scheme
  palette, and what is still missing, widget by widget and state by state across Classic,
  XP, Vista and 2×. Art is always redrawn from original primitives, never copied.
- [docs/api-conventions.md](../../../docs/api-conventions.md) — the public API conventions,
  examples and documented exceptions; [CHANGELOG.md](../../../CHANGELOG.md) lists the
  pre-0.1.0 renames.
- [docs/milestones/](../../milestones/) — what each milestone built, its "Done when"
  criteria, decisions and measured behaviour. The `Notes from the work` sections record
  details the reference screenshots do not show ("Derived, not seen").
  [M6.md](../../milestones/M6.md) tracks the remaining polish.
- [docs/testing.md](../../testing.md) — the full test matrix: in-process harness, Linux
  desktops in Docker, Chromium, and remote Windows/macOS runs.
- [docs/measurements.md](../../measurements.md) — startup, idle memory and CPU, artifact
  sizes, and the measuring commands.
- [docs/milestones/M4-measurements.md](../../milestones/M4-measurements.md) — the theme
  fidelity numbers and how to reproduce them.

## Fidelity harnesses

The XP and Vista fidelity tests print per-region pixel error against lossless reference
captures. They are guidance, not pixel-copying: every part is drawn from original primitives
in `crates/bevel/themes/<theme>/atlas.ron`, and `cargo run -p atlas-gen -- all --check`
rejects a hand-edited atlas.

Reference captures come from local QEMU guests (Windows XP and Vista) with a strict session
workflow; see [docs/testing.md](../../testing.md) §5. Captures stay untracked in
`target/reference/`.

## Look and behaviour rules

New widgets must match the keyboard, mouse and metrics of real Win32 common controls, VCL
(C++ Builder 5) or VS2002 controls. The behaviour catalogue records each such rule and its
test; the appearance matrix records how close each drawn state is. When a behaviour is not
visible in a screenshot, the milestone notes mark it as derived. The art rule is original
pixels and patterns: do not copy Microsoft bitmaps or icons, and do not transcribe a
reference screenshot's pixels. Screenshots supply measurements only.

The theme art is generated from `atlas.ron` recipes; `atlas-gen` enforces the pattern limits
(16-cell patterns, four symbols, eight-stop gradients) so the art stays original and
compact. Fonts are pre-drawn `.bvf` strikes built by `tools/fontgen` from open-source faces;
see `assets/fonts/README.md` for the licences and rebuild commands.

## Where the API is documented

- The crate guide (`cargo doc --open -p bevel`) covers the message model, layout, themes,
  tasks, Canvas/Viewport, testing and the module map.
- This book is the guided tour.
- The examples are the executable reference; the [gallery](../../../examples/gallery/src/main.rs)
  covers the widgets, and `notebook`, `datadesk` and `workbench` cover MDI, grids and docking.
