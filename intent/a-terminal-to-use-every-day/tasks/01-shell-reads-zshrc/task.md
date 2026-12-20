---
kind: task
step: 1
delivers: [R2]
size: 2
---
# Task: Shell pane reads the person's own .zshrc

## What to build

In `crates/server/src/runtime/start.rs`'s test module, add a throwaway-`$HOME` helper, private
to this module (not shared with `login_env.rs`'s own `ThrowawayHome::with_zprofile`, matching
this crate's existing style of per-module test helpers, `runtime/testing.rs`'s own doc), that
writes a `.zshrc` exporting a marker: `export MARK_ZSHRC=1`.

Build a `LoginShell` whose `argv0` is a real `zsh` (not `/bin/sh`, which the existing `login()`
helper in `runtime/testing.rs` uses) and whose `home`/`base_env`'s `HOME` entry point at the
throwaway directory. Start a shell pane through `session.new` with no `program` (the same path
`a_shell_pane_not_only_a_command_pane_gets_the_same_composed_environment`, lines 553-589,
already takes), send `echo MARK=$MARK_ZSHRC\n` as input, and poll the pane's screen for the
marker the same way that test's sibling (`the_servers_own_term_wins_...`, around line 508)
already polls for one.

`launch_spec` (lines 232-270) resolves `Program::Shell` to `vec![self.login.argv0.clone()]`
today - no `-l`, no `-i`. Run the new test and read its result:

- If the marker appears, the test alone is the deliverable; leave `launch_spec` untouched.
- If it does not, change the `Program::Shell` arm to `vec![self.login.argv0.clone(), "-i".
  to_string()]` and re-run the same test until it passes.

Either way, leave `capture_login_environment_sources_the_login_profile_not_the_interactive_one`
(`login_env.rs`) exactly as it is - that test proves a different, already-accepted limit on the
server's own once-per-start environment capture, not the per-pane shell this task changes.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The new test in `crates/server/src/runtime/start.rs` passes.
- `capture_login_environment_sources_the_login_profile_not_the_interactive_one` in
  `login_env.rs` is unchanged and still passes.
- `grep -n "zsh" crates/server/src/runtime/start.rs` shows the real shell, not `/bin/sh`, in the
  new test.
- `just check` passes on this task's own branch.
