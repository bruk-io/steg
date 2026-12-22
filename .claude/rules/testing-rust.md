---
paths:
  - "**/*.rs"
---
# Testing in Rust

Applies to Rust code and tests in steg. These are the techniques for the testing policy; the
policy itself, and how to record evidence on a task, is `.claude/skills/testing/SKILL.md`.

- Name a test by what it proves. Unit tests prove kernel logic and sit beside it in a
  `#[cfg(test)]` module, with no doubles. Functional tests prove behaviour across the server,
  with the outside world faked at the boundary, and sit in the crate's `tests/` folder.
  End-to-end tests run the real server, CLI and app.
- The outside world is the pseudo-terminal, the socket, the clock, the filesystem and the
  window. A fake is a small type implementing the same trait as the real thing and holding its
  state in plain fields; assert on that state, never on which calls were made.
- Do not use a mocking crate on code inside the boundary. A test that needs one is saying the
  decision is tangled with the I/O: move the decision into the kernel and test it there.
- Time, randomness and ids come in as parameters or through a trait. No test sleeps to wait
  for something; it waits on the event.
- A test must not rely on a dropped socket end making its peer's very next read or write fail
  at once: on macOS, `UnixStream::pair()`/`UnixListener::accept()` cannot set `CLOEXEC`
  atomically (the std library's own `sys/net/connection/socket/unix.rs`), so a `fork` elsewhere
  in the same test binary can inherit the dropped end before `CLOEXEC` lands, keeping the peer
  open and the expected failure from happening (TASK-1.113).
- A real temporary directory or a real socket in one is cheap and is not a double.
- A terminal behaviour is tested by feeding bytes in and reading the screen back, not by
  inspecting the emulator's internals.
- A test may `unwrap` (`clippy.toml` allows it in tests); other code may not.
- Run tests with `just test`, never `cargo test` directly: it chooses which crates to run from
  the diff against `origin/main`, so fetch first and don't pick crates by hand.
  `just show-affected` prints what it chose. `just test-all` runs every crate; use it when you
  doubt the selection, and say so in the evidence. `just check-affected` is what a builder
  runs while working, scoped to what the diff can affect; `just check`, the full run, is
  still what a change must pass before it is called done, run once at the final commit - the
  evidence posted on the pull request for that is the full run's own gate line, not a scoped
  run's output.
- When a step fails, the full output is in the log under `.quiet/` that the failure names.
  `STEG_VERBOSE=1` prints everything.
