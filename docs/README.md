# bevel documentation

- [DESIGN.md](../DESIGN.md): goals, architecture, API conventions, theme data model and design decisions.
- [themes.md](themes.md): reference measurements and method for the widgets of Classic, XP and Vista.
- [parity.md](parity.md): the appearance parity matrix: measured, derived and missing states, with the gap worklist.
- [behavior.md](behavior.md): the Win32/VCL behavior parity rules, each with its source and test.
- [testing.md](testing.md): the test layers, commands, snapshots, browser tests, desktop tests and reference VMs.
- [performance.md](performance.md): performance targets, how to measure and the current numbers.
- [book/src/SUMMARY.md](book/src/SUMMARY.md): the user guide for app authors (mdBook layout).
- [api-conventions.md](api-conventions.md): the public API rules, examples and exceptions; [CHANGELOG.md](../CHANGELOG.md) lists the release notes and the pre-0.1.0 renames.
- [releasing.md](releasing.md): releasing bevel and bevel-fonts to crates.io (owner checklist).

The guide's Rust programs live in `docs/book/samples` (a workspace crate included in the
chapters) and its pictures in `docs/book/src/images/` are rendered by
`cargo xtask guide-pictures`. Contributors find the build and picture commands in
[CONTRIBUTING.md](../CONTRIBUTING.md).

The behavior and appearance rules behind the implementation live in [behavior.md](behavior.md),
[themes.md](themes.md), [parity.md](parity.md), [testing.md](testing.md) and
[performance.md](performance.md), plus [DESIGN.md](../DESIGN.md).

See [CONTRIBUTING.md](../CONTRIBUTING.md) for building, testing and proposing a change.
