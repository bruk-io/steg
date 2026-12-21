---
kind: task
step: 5
delivers: [R2, R3, R4]
depends: [04-painting-animates-by-default-unless-steady, 05-the-setting-changed-event-and-broadcast]
size: 5
---
# Task: The cursor-animation setting, end to end

## Why this is sized 5, and not split further

This is plan.md's Step 5, delivering R2, R3 and R4 together, in one task: "a setting that is
listed and settable but read by nothing must not sit on `main`" - the plan's own reason for
not splitting a registry-only task from an app-wiring one, carried forward here rather than
re-decided. Several moving parts across three crates (the sdk registry, the app's startup
sequence, its client-event handling and its window field) is what makes this a 5 rather than
a smaller size, but the approach in each is already settled by the plan and by task 05's own
proven mechanism - no deep unknown remains in any of them, which is why it is not split or
sized higher. Depends on task 04 (`cursor_paint_plan`'s gate already has `steady_requested`,
so this task adds the next input alongside it, never reopening that change) and task 05 (the
event and broadcast mechanism already exist and are already proven against `appearance`).

## What to build

1. **The registry entry.** `crates/sdk/src/setting.rs`'s `settings()` (`:45`) gains a
   second entry, built the same shape as `appearance` (`:23`, `Setting`'s own fields):
   ```rust
   Setting {
       name: "cursor-animation",
       value: ValueKind::Choice(vec!["on".into(), "off".into()]),
       default: "on",
       summary: "Whether a focused, visible block cursor dissolves when idle, unless the \
                 program has asked for a steady one (R1, R5)",
   }
   ```
   This matches the `cli-design` skill's own rule that a name, a colour or an on-off state is
   a property - `set`/`unset`, never a verb of its own - already how every setting here
   works, and reuses `appearance`'s own `Choice` shape rather than inventing a `Boolean`
   vocabulary, exactly as spec.md's own Q1 answer reasons (`doc-2`'s own `ValueKind::Boolean`
   is tied to a CLI switch's value kind, not a setting's). A test the same shape as
   `appearance_is_a_closed_choice_of_system_light_and_dark_defaulting_to_system` (`:61`):
   `cursor_animation_is_a_closed_choice_of_on_and_off_defaulting_to_on`. `every_name_is_
   unique` and `no_setting_declares_a_target_path_or_argv_value` (`:76`, `:88`) need no
   change but now also cover this entry. No dispatch or kernel change: `crates/server/src/
   dispatch/setting.rs`'s `list`/`show` and `crates/kernel/src/setting.rs`'s `Settings::
   value_of`/`set`/`unset` already iterate/validate against `steg_sdk::settings()` with no
   name hardcoded anywhere - confirm this still holds on `main` as this task starts and say
   so on the pull request.

   **Check `asdlc task list a-command-line-a-person-can-read` before adding any CLI-level
   golden for `setting list`/`setting show cursor-animation`.** If that intent's table-output
   rewrite (pull request 170, merged) has had its own tasks cut and built by the time this
   task starts, any such golden follows whichever output form - plain or the new aligned
   table - is live on `main` then. This task's own proof (below) asserts through `dispatch`
   directly either way, so it never needs to guess which form is live to pass.

2. **Painting reads it.** `cursor_paint_plan` gains `animation_enabled: bool`, its gate
   reaching its final form:
   ```rust
   if focused && !steady_requested && animation_enabled && !reduce_motion && !ended {
       return CursorPaint::Dissolve;
   }
   ```
   `cursor_paint_plan_matches_the_engineers_own_table`'s three-input combination (task 04)
   widens to four (`steady_requested`/`animation_enabled`/`reduce_motion`/`ended`), restoring
   the shape the table test had before the plan split the spec's own slices apart. Negative
   control: drop `animation_enabled` from the gate, confirm the `animation_enabled: false`
   row now fails (returns `Dissolve` instead of `Steady`), then revert before committing.
   Post the before/after on the pull request.

3. **The app's own subscription.** `crates/app/src/startup.rs`'s `attach_over` gains two
   more blocking control requests, in the same sequence, before `pane.attach`: `setting.show
   cursor-animation` (seeding the starting value - `event.watch`'s own reply is a `TreeSnap
   shot`, which carries nothing about settings) and `event.watch --for setting.changed
   --all`, registered before the connection is handed to `Client`/`Writer` (matching
   decision-2's own "queue the attach result first, register the attachment's queue second"
   ordering). `Attached` gains `pub cursor_animation_enabled: bool`.

4. `crates/app/src/client.rs`'s `ClientEvent` gains `Setting { name: String, value: String
   }`. `drain`'s surprise arm (`:500-508`, where `Incoming::Request`/`Incoming::Event`/
   `Incoming::UnknownEvent` are grouped as one fatal case today) stops folding `Incoming::
   Event` and `Incoming::UnknownEvent` into that same fatal case: an `Incoming::Event` whose
   `name` is `"setting.changed"` parses through `TreeEvent::parse` and sends `ClientEvent::
   Setting`; any other event name, or a parse failure, and every `Incoming::UnknownEvent`, is
   ignored (a `continue`, not treated as a fatal surprise) - a future server sending an event
   this app's own `--for` filter should have excluded, or a name this build predates, is
   tolerated, not fatal.

5. `crates/app/src/window.rs`'s `AppWindow` gains a field, `cursor_animation_enabled: bool`,
   set from `Attached::cursor_animation_enabled` in `apply_startup_result`. A new, plain
   function (`.claude/rules/rust.md`'s "core and shell": the decision is a function that
   takes data and returns a value; `handle_client_event` itself takes `cx: &mut Context
   <Self>` and cannot be the thing a window-free test calls, confirmed against this
   module's own existing tests, which test free functions, never `AppWindow`'s own methods
   directly), `fn resolved_cursor_animation_enabled(name: &str, value: &str) -> Option<bool>`
   - `Some(true)` for `("cursor-animation", "on")`, `Some(false)` for `("cursor-animation",
   "off")`, `None` for any other name or value, left unchanged rather than guessed. `handle_
   client_event`'s new `ClientEvent::Setting { name, value }` arm calls it and, on `Some
   (enabled)`, sets `self.cursor_animation_enabled = enabled` and calls `cx.notify()`. `paint_
   cursor` reads `self.cursor_animation_enabled` for the gate's new `animation_enabled`
   parameter, in place of a hardcoded `true`.

   **Check `terminal_element.rs`/`window.rs` as `main` has them when this task starts**, not
   as task 04 left them: `drawing-defects-seen-on-first-use` tasks 03/04 may have merged in
   the meantime, each touching `paint_cursor`/`terminal` for an unrelated reason (colour,
   origin computation). Re-read before starting; say on the pull request which state was
   found.

6. **Proof**:
   - **R2**: the registry unit test (negative control: remove the entry, confirm it fails
     "not a registered setting", then revert); a functional test (new, `crates/server/src/
     dispatch/setting.rs`'s own test module) over `dispatch`'s `list`/`show`, asserting the
     new entry's `name`/`value`/`default` come back unchanged from the registry (same
     control).
   - **R3**: the app-half unit test extending `cursor_paint_plan_matches_the_engineers_own_
     table` (above). No separate kernel-half control needed: `Settings::set`/`unset` for
     `cursor-animation` exercises the same generic machinery already proven for `appearance`.
   - **R4**: task 05's connection-level test, re-run with `("target", "cursor-animation")`
     in place of `("target", "appearance")` - the same mechanism, now against the real
     setting; the unit test over `resolved_cursor_animation_enabled` (`Some(false)` for
     `("cursor-animation", "off")`, `Some(true)` for `("cursor-animation", "on")`, `None`
     for `("appearance", "dark")`). Negative control: make the function always return
     `None`, or always `Some(true)`, and confirm the first case fails; revert, post the
     before/after.

## Standing limits

- Run project commands only through `just`; never run Zig by hand, and never edit anything
  under `third_party/`.
- Never paste raw environment output or raw failing test output into a commit, pull request
  or comment.
- Follow the `cli-design` skill for the setting's name, values and grammar; say on the pull
  request which of its "Checking it" items were confirmed and how.
- If the CLI's readable-table output (`a-command-line-a-person-can-read`) has tasks cut and
  built on `main` by the time this task starts, any CLI-level golden this task adds follows
  whichever output form is live then, never a form from an earlier snapshot.
- The branch and the task document come only from `asdlc` (`asdlc task start
  the-cursor-animates-by-default/06-the-cursor-animation-setting-end-to-end`, never a branch
  or file made by hand); frontmatter is never hand-edited.
- Every skill this task's own work touches is followed in full, with the orchestrator
  standing in for the requester wherever a skill would otherwise ask the requester something
  - in particular the `testing` skill before writing or changing any test, and the
  `cli-design` skill as noted above, and before this task is called done.
- Read `asdlc requirement show the-cursor-animates-by-default.R2`, `.R3` and `.R4` before
  starting - this task delivers all three.
- The tree is never edited while `just check` is running.
- Anything found beyond this task's own text, or beyond `the-cursor-animates-by-default`'s
  plan and spec, stops work and is reported rather than built around - the task document or
  the spec is amended first, by its own pull request.
- The pull request's push is verified before this task is called done (e.g. `gh pr view <n>
  -R bruk-io/steg --json headRefOid,changedFiles`).

## Done when

- `settings()` lists `cursor-animation` (`Choice(["on", "off"])`, default `"on"`), and
  `cursor_animation_is_a_closed_choice_of_on_and_off_defaulting_to_on` passes.
- `cursor_paint_plan` takes `animation_enabled: bool` as its gate's fourth input, and the
  rewritten table test passes with all four inputs; its negative control (dropping
  `animation_enabled`) was run, shown to fail, and reverted - posted on the pull request.
- `startup.rs` seeds the window's starting value via `setting.show cursor-animation` and
  subscribes via `event.watch --for setting.changed --all` before the connection is handed
  off; `Attached` carries `cursor_animation_enabled`.
- `client.rs`'s `drain` no longer treats `Incoming::Event`/`Incoming::UnknownEvent` as
  fatal; a `setting.changed` event for `cursor-animation` reaches `ClientEvent::Setting`, any
  other event or a parse failure is ignored, not fatal.
- `resolved_cursor_animation_enabled` exists, is tested without a window (the `Some`/`Some`/
  `None` cases above), and `AppWindow::cursor_animation_enabled` updates from it on every
  matching `ClientEvent::Setting`, feeding `paint_cursor`'s gate.
- A test of `resolved_cursor_animation_enabled` (amended 2026-12-21, see below), window-free
  like the `Some`/`Some`/`None` cases above, confirms applying it twice for the same
  `("cursor-animation", value)` - or once more for the value `cursor_animation_enabled`
  already holds - resolves to the same `bool` as applying it once: the value this task's own
  §5 feeds into `cursor_animation_enabled` on every matching `ClientEvent::Setting` is
  unchanged by a repeat.
- R2, R3 and R4's proof, listed above, all exist and pass, with every negative control run,
  shown to fail, reverted, and posted.
- The pull request names whichever state of `terminal_element.rs`/`window.rs`
  (`drawing-defects-seen-on-first-use` tasks 03/04 merged or not) this task started from,
  and states which `cli-design` checklist items were confirmed and how.
- `just test -p steg-sdk -p steg-server -p steg-app` passes (or whatever `just show-
  affected` selects for the real diff). `just check` passes on this task's own branch, built
  on top of tasks 04 and 05.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.

## Amended 2026-12-21

Decided by the orchestrator, standing in for the owner, in the same pull request that amends
task 05 (verdict: https://github.com/bruk-io/steg/pull/235#issuecomment-7928034643).

**The app's own handling of `setting.changed` must tolerate a repeat or an unchanged value.**
Task 05's own amendment, dated 2026-12-21, records that `emit_setting_changed_event` broadcasts
unconditionally, reading the setting's resulting value after dispatch with no comparison
against the value before the request - a `setting.set` to the value already stored still
broadcasts. §4-§5 above's `ClientEvent::Setting` arm and `resolved_cursor_animation_enabled`
must give the same result whether the same event arrives once or twice, or carries the value
`cursor_animation_enabled` already holds, not only whether it changes anything: nothing here
may assume a change happened just because the event arrived. The test for this, added to
"Done when" above, is of `resolved_cursor_animation_enabled` itself, window-free - §5's own
reasoning for why `handle_client_event` cannot be the thing a window-free test calls still
holds and is not reopened here.

**Checked, not assumed: this task's own proof does not prescribe task 05's §7 control.** §2's
negative control drops `animation_enabled` from `cursor_paint_plan`'s own gate; §6 R2's
negative control removes the `cursor-animation` registry entry; §6 R4's negative control makes
`resolved_cursor_animation_enabled` always return `None`, or always `Some(true)`. None of the
three swaps `broadcast_to_every_subscriber` for the session-scoped `broadcast` - the control
task 05's own amendment corrected, read directly against this task's own §2 and §6 text, not
against a summary of it. This task's own proof needed no correction to match.
