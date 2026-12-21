---
kind: intent
author: Bruk Habtu
---
# Intent: Tests that fail only when the machine is busy

## Problem

A number of tests fail now and then when the machine is busy and pass when re-run alone. Over the last two days of work each such failure cost a re-run of a full check (eight to thirty minutes), twice held a reviewed pull request from merging until CI was re-run, and, worse, teaches everyone to shrug at a red result. The requester wants them fixed at the cause, not retried or loosened.

The requester named the following tests, by name, from what builders and reviewers reported. Each was found in the code and its file and full name confirmed; for each, here is a first reading of what kind of thing it is waiting on - marked as a reading, not a diagnosis, since none of these have been run under load yet to confirm it.

- `a_genuine_flood_on_a_data_stream_never_delays_a_control_reply` (`crates/server/src/outbound.rs`, `tests` module): asserts that a control reply's latency, measured against the real clock, stays under 500 milliseconds while a second thread floods the same `Outbound` with 5,000 queued data frames and a third thread (the writer) drains both onto a real `UnixStream` pair. A tight timing bound raced against real thread scheduling, not a fixed sleep.
- `connection_cleanups_drop_sweeps_every_attachment_it_still_holds` (`crates/server/src/connection.rs`, `tests` module): waits for `ConnectionCleanup`'s `Drop` to finish its sweep via `wait_for_attachment_count`, a polling loop bounded at 5 seconds with a 5-millisecond sleep between checks of real `Runtime` state. A bounded poll on real cleanup work running on another thread, not a fixed sleep by itself, but the 5-second bound could be tight if that sweep is delayed by machine load.
- `accept_errors_spin_without_a_backoff_negative_control` (`crates/server/tests/accept_backoff.rs`): the stated negative control for `accept_errors_back_off_instead_of_spinning`. It spawns a real subprocess fixture, opens real sockets to exhaust that process's file descriptors, and counts accept-error attempts occurring within a fixed 500-millisecond wall-clock sampling window, asserting the count is at least three times the paired test's own bound (150). A real process and real descriptor exhaustion, measured by how many attempts happen inside a fixed window - the measured rate itself depends on how much scheduling that window actually gets under load.
- `a_declared_size_reaches_the_pty_and_is_reported_on_every_attached_stream` (`crates/server/tests/attach.rs`): a real server, two real socket connections and a real pty-backed shell pane. Waits via a polling loop (`drain_until_size`) bounded at 5 seconds for specific screen sizes to arrive on each stream, including one step that sends `stty size` as real input to the real shell and waits for its real reply. Several real sockets and a real pty, each waited on with its own 5-second bound.
- the sdk's `connects_without_spawning_when_a_listener_is_already_bound` (`crates/sdk/tests/local_socket.rs`): binds a real `UnixListener` at a path from `unique_socket_path()` (a path built from this process's own pid plus an atomic counter, so a collision with another concurrently running test binary is not a realistic reading here), then expects `connect` to succeed against it. `connect`'s own source (`crates/sdk/src/local_socket.rs`) shows its very first attempt is a plain `UnixStream::connect`, which succeeds immediately because the listener is already bound and the kernel queues the connection whether or not anything has `accept`ed it yet; the 200-millisecond `connect_timeout` the test sets is never reached, because that only guards the retry loop after a spawned server, which this path never enters. So, read at its source, this test does not wait on anything at all - a real socket is the only thing it depends on, not a timing bound or a shared path.
- `client::tests::stop_unblocks_and_joins_the_reader_thread_within_the_tests_own_bound` (app; `crates/app/src/client.rs`, `tests` module): runs `Client::stop()` on a background thread and waits on a channel with a fixed 2-second `recv_timeout` (the test's own `bounded` helper) for it to finish joining a real reader thread that is blocked in a real socket `read()`. A tight, fixed 2-second bound on real thread scheduling and a real blocking read actually unblocking.
- `a_pane_page_replys_ok_value_decodes_into_a_successful_page_event` (app client; `crates/app/src/client.rs`, `tests` module; the one the requester says once hung in CI until the fifteen-minute step limit): waits with `wait_for_event`, a bare `try_recv()` loop bounded at a fixed 2-second deadline, on a channel fed by a real `Client` reader thread reading a real socket. The request it is waiting for an answer to is sent by `read_request` (also in this test's own helpers), which is itself bounded at a fixed 2 seconds, reading the same real socket with a 50-millisecond read timeout. Every wait on this path, read at its source, is bounded at 2 seconds or under - nothing read so far accounts for a fifteen-minute hang. The hang the requester reports must therefore come from something not yet read: either a mechanism outside these bounded waits (for instance a thread left blocked elsewhere that keeps the whole test process from exiting, which a bounded wait inside one test does not protect against) or something closer to a real defect. This is carried forward as part of Q2, not read any further here.
- `crates/server/tests/idle_stop.rs::an_explicit_starts_runtime_behaves_correctly_through_a_full_lifecycle`: confirmed at that path. Starts a real server on a real socket, opens a connection, calls `session.new` then `session.close`, opens a fresh connection to prove the server is still listening, calls `stop()`, and waits on `join_within(server_thread, Duration::from_secs(5))`. A fixed 5-second bound on a real thread joining after a real stop handshake over a real socket - matching the requester's own report that a CI run once failed to return within five seconds of being stopped.
- `pane::attach_tests::attaching_returns_the_panes_current_screen_and_updates_follow_it` (`crates/server/src/pane.rs`, `attach_tests` module): runs a real pty (`sh -c exec cat`), waits via a polling loop bounded at 5 seconds for echoed input to land on the held screen, then detaches and calls `assert_nothing_arrives(Duration::from_millis(200))`. That last step is a fixed-duration negative assertion: it waits out a period rather than waiting for an event, so a byte that was always going to arrive, just slightly late under load, could land inside that 200-millisecond window and fail the test for a reason that is about timing, not about whether the detach itself worked. This is the "a byte arrived when nothing should have been sent" test the requester named.
- `crates/steg/tests/cli_output_formats.rs::record_renders_quiet_through_a_real_server`: confirmed at that path. Spawns a real server process at a real socket (`ServerAtSocket`), waits on `wait_for_socket` with a 5-second bound, then runs the real `steg` binary as a subprocess twice. Several real process spawns and a real socket, each a candidate for taking longer to start on a loaded machine.
- `steg-server::routing::stopping_through_a_real_connection...`: the requester asked for the full name. It is `stopping_through_a_real_connection_ends_a_real_programs_process_and_frees_the_socket`, in `crates/server/tests/routing.rs`. It spawns a real shell process that writes its own pid to a file then sleeps, polls the filesystem for up to 10 seconds (10-millisecond sleeps) for that pid file, stops the server and bounds the thread join, checks with a real `kill -0` that the process ended, then starts a second real server at the same socket path and polls for up to 5 seconds (5-millisecond sleeps) for it to start accepting. Real process, file and socket operations throughout, with several separate bounded polls that real process scheduling under a loaded machine could outrun.
- `detaching_releases_the_claim_and_the_survivor_returns_to_its_own_declared_size` (`crates/server/tests/attach.rs`; the requester reports it failed with a bad file descriptor): a real server, two real socket connections, one real pty-backed pane, waiting via a polling loop bounded at 5 seconds for specific screen sizes after a detach. The "bad file descriptor" detail itself was not found anywhere in this test, this file, or the rest of the repository (checked by searching the whole tree for "bad file descriptor" and "EBADF" - the only other hit is an unrelated, deliberately-injected error code in `crates/server/src/listen.rs`'s own tests). It is recorded here only as the requester's own account of how the failure showed itself, not something read at its source in the test.

Out of scope, in the requester's words: GitHub's own runner shortages (jobs that never start), and making the checks faster (a shared build cache is a separate idea).

## Proposed outcome

- A full `just check` on a busy machine, and CI, fail only for a real defect.
- Each of the twelve tests named above either waits on the condition it means rather than on time, or has a bound with a stated reason and enough margin, or is restructured so it cannot interfere with its neighbours.
- There is a way to show a fix worked - for example a recipe that runs a named test many times, alone and under load - so "fixed" is evidence and not hope.

## Affected users and systems

- Every builder and reviewer.
- The orchestrator.
- The owner's trust in a green result.
- The twelve tests named above, and the code and harness helpers (`wait_for_attachment_count`, `wait_for_event`, `drain_until_size`, `assert_nothing_arrives`, `bounded`, `ConnectionSupply`, `CountReader`, and the real sockets, ptys and subprocesses they each depend on) they are built from.

## Constraints

- No test is deleted, skipped, or marked ignored.
- No test is wrapped in a retry.
- No test's only change is a longer timeout.
- What each test proves stays proved.
- Negative controls keep failing for their stated reason.

## Open questions

### Q1: Are several of these one underlying cause?

The requester notes that several are in the server's tests and involve real sockets or ptys.

### Q2: Is any of these a real defect in the product that only shows under load, which would matter more than the test?

The requester would look first at the hung page-decoding test (`a_pane_page_replys_ok_value_decodes_into_a_successful_page_event`) and the one where a byte arrived when nothing should have been sent (`attaching_returns_the_panes_current_screen_and_updates_follow_it`).

### Q3: Is running four builds at once a condition the tests should be expected to survive?

The requester's own view is yes, since CI runners are slower still, but this is recorded as a question for the spec to answer or carry forward.
