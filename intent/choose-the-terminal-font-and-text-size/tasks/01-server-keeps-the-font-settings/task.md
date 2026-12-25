---
kind: task
step: 1
delivers: [R1, R2]
size: 2
---
# Task: The server keeps and checks the five terminal font settings

## What to build

Step 1 of `intent/choose-the-terminal-font-and-text-size/plan.md`. Read `spec.md` R1 and R2. The server keeps and checks five settings; the window does not draw with them yet.

- `crates/sdk/src/setting.rs`: after `appearance` (and after any entry added since), add `font` (`Text`, `auto`), `font-size` (`Integer`, `13`), `line-height` (`Text`, `auto`), `ligatures` (`Choice` of `on`, `off`; default `off`) and `font-fallbacks` (`Text`, empty). Bring the doc comment on `settings()` up to date.
- `crates/kernel/src/setting.rs`: after `accepts` has checked the kind, `Settings::set` checks by name: `font-size` 6 to 72; `line-height` `auto` or 6 to 144; `font` not empty; `font` and `font-fallbacks` at most 256 bytes with no `char::is_control` character. A refusal is `Error::InvalidSettingValue` and changes nothing. Put these checks in one function that a value from a config file can be given to as well. No check of installed families.
- `crates/server/src/dispatch/setting.rs` and the CLI are generic over the list and need no change. Update `crates/server/tests/dispatch/setting.rs`, which expects the records there are today.
- New `crates/steg/tests/cli_settings.rs` (or add to it if it exists): `setting list`, `show`, `set` and `unset` for each of the five against a real server.
- If `keep-settings-in-a-python-config` is already built, its `steg.Config` gains these five fields here, as that spec's R2 asks.

A running server has to be restarted to know the new names. Say so in the pull request.

## Done when

- A test in `crates/sdk/src/setting.rs` asserts the five names, kinds and defaults.
- Tests in `crates/kernel/src/setting.rs` cover each refusal of R2 and both boundaries of each range and length, and assert the value is unchanged after a refusal.
- `crates/steg/tests/cli_settings.rs` lists, shows, sets and unsets all five, and shows that `steg setting set font-size --value 200` exits non-zero.
- `just check` passes.
