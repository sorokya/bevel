# Releasing bevel

This is the checklist for publishing a release of `bevel-fonts` and `bevel` to crates.io.
Releases are published by GitHub Actions from a `vX.Y.Z` tag with crates.io **trusted
publishing**; no crates.io token is stored in GitHub. The workflow lives in
`.github/workflows/release.yml`.

Publishing is never automatic on a push to `master`. It runs only for a `v*` tag (or by hand
as a dry run with `workflow_dispatch`).

## One-time setup (owner, by hand)

These steps are done once before the first `0.1.0` release.

### 1. Create the `release` environment in GitHub

GitHub repository → **Settings → Environments → New environment**, name it `release`.
Under **Deployment protection rules**, add yourself (or the release approvers) under
**Required reviewers** and save. Every publishing job waits for approval in this
environment.

### 2. Publish the first `bevel-fonts` version by hand

crates.io trusted publishing can only publish a crate that already exists on crates.io
(“Your crate must already be published to crates.io (initial publish requires an API
token)”, <https://crates.io/docs/trusted-publishing>). `bevel` already exists as the
0.0.1 placeholder owned by the owner, but `bevel-fonts` has never been published.

For `0.1.0` this is done after the release commit passes CI (steps 1-3 under "Every
release" below) and before tagging/pushing the `v0.1.0` tag (step 5). From that release
commit (the commit that has the release's version in `Cargo.toml` and the finished
`CHANGELOG.md`), create a crates.io API token in **Account Settings → API Tokens** with
publish access for `bevel-fonts` (or the narrowest token crates.io offers), then:

```sh
cargo login
# paste the token when asked (or use: export CARGO_REGISTRY_TOKEN=...)
cargo publish --locked -p bevel-fonts
cargo logout
```

`cargo logout` (or revoking the token in crates.io **Account Settings → API Tokens**) after
the publish removes the local token. The token is not needed in GitHub.

Check that crates.io now lists `bevel-fonts` 0.1.0 before continuing.

### 3. Configure trusted publishing for both crates

In crates.io:

1. Sign in, open the **bevel-fonts** crate → **Settings → Trusted Publishing → Add**.
2. Choose **GitHub** and fill in:
   - Repository owner: `sorokya`
   - Repository name: `bevel`
   - Workflow filename: `release.yml`
   - Environment: `release`
3. Save. Repeat on the **bevel** crate's **Settings → Trusted Publishing** page with the
   same four values.

The workflow filename and environment name must match `.github/workflows/release.yml`
(`release.yml` and `release`) exactly. If the workflow is renamed later, update both crate
entries on crates.io.

Optionally, after the first successful automated publish, enable **Trusted Publishing
Only** in each crate's settings and revoke the one-time API token.

## Every release

1. **Bump the version.** In the root `Cargo.toml`, change `version` in
   `[workspace.package]` and the `version` fields of the `bevel` and `bevel-fonts` entries
   in `[workspace.dependencies]`. Both crates inherit the workspace version. Update
   `Cargo.lock` (for example with `cargo check --workspace` or `cargo metadata`), and
   update EO Studio's `Cargo.lock` in its repository if its path dependency changed.
2. **Write the release notes.** Update `CHANGELOG.md`: the release section is
   `## X.Y.Z` (without `(unreleased)`), with the changes in plain language. The workflow
   refuses to release a heading that is missing, has no body, or still says `unreleased`.
   Update version lines in the READMEs and guide if the minor version changed
   (`bevel = "0.1"`).
3. **Push to `master` and wait for CI.** All checks, including the `Packages` job that
   runs `cargo package -p bevel-fonts -p bevel --locked` and the semver check, must be
   green on that exact commit. The release workflow also refuses a commit without a
   successful `CI` run.
4. **Dry run.** From the repository root:

   ```sh
   gh workflow run release.yml --ref master
   ```

   or GitHub → **Actions → Release → Run workflow** on `master`. The dry run performs the
   version/changelog checks, the green-CI check, builds and verifies both packages, and
   runs `cargo publish --dry-run` for the packages not yet on crates.io. It never requests
   a token, publishes a crate, or creates a GitHub release. It still uses the `release`
   environment if an approval is configured, and it checks the tag only when run on a tag.
5. **Tag the release.** On the green release commit:

   ```sh
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

   The tag must be `v` + the exact version of both crates. Do not create the GitHub
   release by hand.
6. **Approve the publish job.** In GitHub → **Actions → Release**, open the run for the
   tag and approve the `release` environment deployment. The workflow then:
   - checks the tag and both crate versions, the `CHANGELOG.md` section and that `CI` is
     green for the commit;
   - verifies both packages with `cargo package`;
   - publishes `bevel-fonts` unless that version is already on crates.io (the very first
     version was published by hand in the one-time setup);
   - waits for the new `bevel-fonts` version to reach the crates.io index, then publishes
     `bevel` unless that version already exists, authenticating with
     `rust-lang/crates-io-auth-action` and `id-token: write`;
   - creates a GitHub release tagged `vX.Y.Z` with the `CHANGELOG.md` section as notes.

   If a version is already published, the workflow skips that crate, so re-running a
   partially failed release is safe. If `bevel-fonts` has never been published at all, fix
   the one-time setup first rather than expecting trusted publishing to create it.
7. **Check the result.** Wait for docs.rs to build the new versions for both crates, and
   confirm the GitHub release notes contain the new `CHANGELOG.md` section. Then start the
   next `(unreleased)` changelog section and bump the version for the next cycle.

## GitHub repository page text

Set these once by hand in the repository's **Settings → General**; they are not applied by
the workflow.

**Description** (331 characters, crates.io/GitHub limit 350):

```text
bevel is a cross-platform Rust GUI library for building desktop and WebAssembly apps that look and feel like classic 2002-era Win32 applications. It draws its own windows, widgets and themes (Classic, XP and Vista), includes docking, MDI, a GDI-style Canvas, a GPU Viewport, bundled free bitmap fonts and an offscreen test harness.
```

**Website / homepage:**

```text
https://sorokya.github.io/bevel
```

**Topics** (up to 10):

```text
rust
gui
gui-library
win32
retro
widgets
theming
desktop
wasm
webassembly
```
