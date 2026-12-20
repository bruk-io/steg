---
kind: task
step: 3
delivers: [R4]
size: 2
---
# Task: server: the alternate-screen capture test orders on a signal instead of racing the pty

## What to build

**The problem.** `pane_capture_scrollback_returns_nothing_while_the_alternate_screen_is_active`
in `crates/server/tests/pane_capture.rs` (around line 603, the assertion "the pane must start
on the primary screen") fails intermittently under load: locally in `just check`, under the
`race-fixture` and `accept-backoff-fixture` feature runs, and once in CI. Several independent
workers hit it the same day; it passes alone. One reading, unverified: the pane's own program
(`new_pane_running`'s shell command, `sh -c "...; printf '\033[?1049h'; cat"`) prints its lines
and then enters the alternate screen with no barrier the test waits on, so under load the
program can win the race and already be on the alternate screen by the time `attach()`'s own
snapshot is taken.

Do, in this order:

1. Reproduce it first. Read the test and its helpers (`new_pane_running`, `attach`,
   `wait_for_alternate_screen`, `capture`, `send_input`-style helpers in sibling files such as
   `attach.rs` and `pane_page.rs`) and confirm the cause by reasoning from the code AND by
   making it fail on demand - for example a scratch delay inserted before the test's own first
   assertion, or running the test file repeatedly under load. Report the real cause on the pull
   request. If it is not a test race but a product defect (for example `pane.capture
   --scrollback` or the alternate-screen fact genuinely wrong at some moment), stop and report:
   do not paper over it.
2. Fix the TEST so it is deterministic without weakening what it proves: it must still prove
   that scrollback capture returns rows on the primary screen, nothing while the alternate
   screen is active, and rows again after leaving it. Make the pane's own program wait for a
   signal the test sends before entering the alternate screen - for example, block on reading a
   line of input, which the test sends only after its primary-screen assertions - following the
   patterns this test crate already uses (the `read -r line` idiom `pane_send.rs` already uses
   to make a pane's program wait on input, and the `send_input` helpers `attach.rs`/
   `pane_page.rs` already have). No longer timeouts, no retries, no `#[ignore]`.
3. Prove it: the scratch delay that made it fail before now passes against the fixed test; run
   the test file 30 times in a row under each of the feature sets `just check` uses for
   `steg-server`, while another build runs at the same time, all 30 passing for each feature
   set; then `just check`.
4. While there, look only (do not fix) for the same no-barrier pattern in the other server
   timing tests named as flaky today, and list what you find on the pull request:
   `outbound::tests::a_genuine_flood_on_a_data_stream_never_delays_a_control_reply`,
   `connection::tests::connection_cleanups_drop_sweeps_every_attachment_it_still_holds`, and
   `accept_errors_spin_without_a_backoff_negative_control` in
   `crates/server/tests/accept_backoff.rs`.
5. Commit, push, open the pull request: say what raced, how it is now ordered, and what is
   proved. Evidence as the testing skill says. `gh pr ready`. Do not merge.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The intermittent failure is reproduced on demand (a scratch delay, or repeated runs under
  load) before any fix, and the real cause is confirmed and stated on the pull request: a
  timing race with no barrier, or, if the investigation finds otherwise, a stop-and-report
  naming the real defect instead.
- `pane_capture_scrollback_returns_nothing_while_the_alternate_screen_is_active` orders the
  pane's entry into the alternate screen on a signal the test itself sends, after its own
  primary-screen assertions, reusing this test crate's own existing wait-on-input idiom rather
  than inventing a new one.
- The test still proves all three of its original claims: rows on the primary screen before the
  excursion, nothing while the alternate screen is active, and rows again after leaving it - no
  assertion weakened or removed to make the test pass.
- No fixed sleep, no longer timeout, no retry loop and no `#[ignore]` were added anywhere in the
  fix.
- The scratch delay used to force the failure in step 1 now passes against the fixed test, shown
  on the pull request as the negative control's passing half, paired with the failing run it was
  run against.
- The fixed test passes 30 consecutive runs under each feature set `just check` uses for
  `steg-server`, run while another build runs concurrently, and `just check` passes - both
  posted as evidence on the pull request at the final commit.
- The three other named tests are only looked at for the same no-barrier pattern, not changed,
  and what was found - whether the pattern is present or not, for each of the three - is listed
  on the pull request.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
