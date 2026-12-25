---
kind: task
step: 1
delivers: [R1, R16]
size: 5
---
# Task: A program is answered, and `steg status list` shows its reports

## What to build

Plan step 1 (R1, R16). It is a 5 because it goes through every layer at once: a patch to the vendored engine wrapper, the kernel, the server's pane worker, a new SDK method and noun, and the CLI that is generated from it. It is not split, since no half of it can be tried.

- `third_party/ghostty-vt-patched/src/terminal.rs`: register `GHOSTTY_TERMINAL_OPT_PROGRAM_STATUS` as `Event::ProgramStatus` (state, kind, progress, `id`, `app`, `title`, `msg`, copied during the callback), and add `prompt_kind` to `SemanticPromptEvent` (task 09 needs it). Put the diff in `third_party/ghostty-vt-patched/program-status.patch`, applied after `semantic-prompt.patch`, and update the patch notes and re-verifying commands in `third_party/README.md`.
- `crates/kernel/src/terminal.rs`: `drain_events` queues reports, taken by a new `take_reports`; `is_reply_to_pass_on` also passes the answer to `ESC ] 7501 ; ?`, and nothing else new.
- `crates/kernel/src/records.rs` (new), pure: a report makes or replaces the record of its `id`; `clear` removes it (an empty `id` removes all, which is also what the engine sends on RIS). It keeps `state`, `kind` and `progress` only. `title`, `msg` and `app` are NOT kept until task 02 strips them, so no program's text reaches a terminal from `main` before then.
- `crates/server/src/pane.rs`: the worker sends each report to the event thread as `PaneEvent::Reports`.
- `crates/kernel/src/pane.rs` and `tree.rs`: each pane holds its `Records`.
- `status.list` in `crates/sdk/src/description/methods/status.rs` (new), a `status` entry in `nouns.rs`, `crates/server/src/dispatch/status.rs` (new), and `StatusRecord` in `crates/sdk/src/record.rs` with `pane`, `id`, `state`, `kind`, `progress`, `app`, `title`, `msg`, `shown`. `shown` is false until task 04. It is the only shape that carries the text.
- `docs/spec/doc-2 - Spec-CLI.md` sections 3 and 8 gain `status list`.

`PROTOCOL_VERSION` does not change.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- In a pane, `printf '\e]7501;state=working:progress=40\a'` and then `steg status list` shows the record.
- `crates/server/tests/terminal_replies.rs` shows the query answered when sent with BEL and with `ESC \`, each ended the same way, and a report and a clear writing nothing back (R1).
- `crates/server/tests/dispatch/status.rs` checks every column across panes, and `crates/steg/tests/cli_output_formats.rs` covers `status list` with and without `--json` (R16).
- No `title`, `msg` or `app` text is stored or listed yet.
- `program-status.patch` and `third_party/README.md` are updated, and doc-2 lists `status list`.
