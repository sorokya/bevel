# Delegated agent workflow

How work on bevel is split between a lead agent (Claude Code) and worker agents run through
[opencode](https://opencode.ai). The lead plans, briefs, reviews, merges and runs the final
cross-platform checks. The worker, `opencode-go/deepseek-v4.1-flash` by default, does the
implementation, the art and the review scaffolding (crop, diff and comparison scripts). This file
records the workflow so a new session can pick it up; [AGENTS.md](../AGENTS.md) still holds the
project rules every agent follows.

## Roles

| Lead (Claude) | Worker (DeepSeek through opencode) |
| --- | --- |
| Turns the request into a self-contained brief | Implements, runs targeted tests while iterating |
| Reviews the diff, zoomed images and pixel dumps | Builds comparison sheets and pixel-error tables |
| Merges into `master`, runs the full checks | Runs the local checks once at the end |
| Runs `cargo xtask remote mac/win …` itself | Never touches the remote machines unless told |
| Commits | Never commits |

The lead does not write the bulk of the code. Trivial fixes found in review (a missing brace, a
merge conflict) are done directly; anything larger goes back to the same worker session.

## One run, start to finish

1. **Worktree.** Each run gets its own detached worktree and Cargo target folder next to the repo,
   never under `/tmp` (too small for `target/`):

   ```sh
   git worktree add -q --detach ../unnamed-gui-lib-wt/<name> HEAD
   # in the brief: CARGO_TARGET_DIR=../unnamed-gui-lib-wt/target-<name> (absolute path)
   ```

   Check free disk space (`df -h`) before starting several runs; each target folder is 30–50 GB.

2. **Brief.** The worker cannot see the conversation. Each brief states the goal, the files and
   patterns to follow, the constraints, "done when" criteria and a short report format. Always
   include:
   - **Output limits.** The delegate plugin kills a run whose captured output exceeds
     `OPENCODE_DELEGATE_MAX_CAPTURE` (16 MiB here). Read large files only with `grep -n` plus
     ranges of at most ~150 lines, pipe command output through `tail`/`grep`, open at most 6–8
     images per run, and never print image bytes to stdout.
   - **Speed.** Batch reads and edits; run only targeted tests (`-p <crate> <filter>`) while
     iterating, and the full suite plus one `cargo xtask web-test --update` at the end.
   - **Art rule.** Screenshots give measurements only; draw parts from primitives in `atlas.ron`
     with dedicated roles, never copied pixel grids (see AGENTS.md).
   - **VM rule**, when captures are needed: take the lock, capture hover/pressed/open states in
     every scheme, restore the guest (all windows closed, Luna Blue / Vista Basic), suspend, unlock
     (AGENTS.md "Reference VM captures").
   - "Don't commit. Don't use the remote machines."
   - A distinct title prefix (`PARITY5:`, `STRINGS:` …) that stays the same for follow-ups.

3. **Start and watch.** Start with `delegate_async` (model, title, `cwd` = the worktree, an
   `idle_timeout_s` of ~2400). Resume a session with its `session_id` and the same title. Wait for
   the opencode process rather than polling:

   ```sh
   # the [X] bracket stops pgrep matching the watcher's own command line
   while pgrep -f 'opencode run.*[P]ARITY5' >/dev/null; do sleep 30; done
   ```

   Collect the result with `task_result` (`wait_s` ≤ 30). "Failed to execute statement" is an
   opencode SQLite lock error that often arrives after the work is complete: inspect the worktree
   before re-running. Afterwards check for processes the run left behind
   (`ps -eo pid,etime,pcpu,args | grep target-<name>`, `docker ps`) and stop only those.

4. **Review.** Execution success is not acceptance.
   - Read the diff; grep it for absolute home paths and other machine-specific paths.
   - For visual work, open zoomed bevel-vs-capture sheets and dump pixel values: the whole border
     band on every edge, in every scheme, plus hover/pressed/open states. Overall error scores and
     thumbnails have hidden real faults (scuffed Olive/Silver borders, a solid-orange radio hover).
   - Treat any "derived" cell in [parity.md](parity.md) as suspect.
   - Send problems back to the same session with precise pixel coordinates and expected values.

5. **Merge** into the main tree:

   ```sh
   (cd ../unnamed-gui-lib-wt/<name> && git add -A && git diff --cached --binary HEAD) > <name>.patch
   git apply --3way <name>.patch
   ```

   Resolving conflicts:
   - `docs/milestones/M6.md`: `python3 tools/merge/resolve_m6.py docs/milestones/M6.md`, then fix
     section numbers by hand if the run added more than one section.
   - Export lists in `lib.rs`: `python3 tools/merge/union_exports.py crates/bevel/src/lib.rs`.
   - Generated PNGs (`atlas.png`, `atlas.roles.png`): `git checkout --ours`, then
     `cargo run -p atlas-gen -- all`.
   - Snapshots: regenerate with `BEVEL_UPDATE_SNAPSHOTS=1 cargo test --workspace --locked`, the
     same with `-p bevel --all-features`, and `cargo xtask web-test --update`; review them; delete
     `*.new.png`.

6. **Checks.** Run the "Before you finish a change" list in AGENTS.md. In addition, the lead runs
   the remote machines itself, mac and win in parallel:

   ```sh
   cargo xtask remote $h -- cargo test -p bevel --all-features --locked
   cargo xtask remote $h -- cargo test --workspace --locked
   cargo xtask remote $h --fetch target/desktop-drive -- cargo xtask desktop-test all  # platform changes
   ```

   Two jobs on the same remote overwrite each other's `~/bevel`, so only one job uses a host at a
   time. Before skipping `cargo xtask linux-ui` for an "example-only" change, grep
   `tools/linux-ui/smoke.sh` for log lines the changed example prints.

7. **Commit and clean up.** Commit with the usual message style, then
   `git worktree remove --force ../unnamed-gui-lib-wt/<name>` **and**
   `rm -rf ../unnamed-gui-lib-wt/target-<name>`; `git worktree remove` leaves the target folder,
   and leftover ones once filled the disk.

## Running several at once

Keep up to three runs going when the work splits cleanly into separate files (8 cores). Each run
has its own worktree and target folder. Only one run at a time may hold the VM lock or use a remote
host; runs that need one wait for it. Start the next run as soon as one lands.
