---
kind: task
step: 1
delivers: [R1, R2, R3, R4, R5, R6]
size: 5
---
# Task: The option-key setting, and Option types characters

## What to build

Step 1 of `intent/type-as-in-any-mac-terminal/plan.md`; read that step, the spec's R1 to R6, its Design and its area of concern C3 first. Today Option with a printable key always sends Escape and the base key, so characters such as `#` on a UK layout cannot be typed.

**First, the live try (C3), which needs a person.** Make `key_to_bytes` in `crates/app/src/keys.rs` return `None` for Option (not Ctrl) with a printable key, build with `just build-app`, and ask the owner to type Option-3 and then Option-E E at a shell prompt. If the characters do not arrive, or `é` does not arrive once, stop and tell the owner: the spec's design is wrong and nothing else here is built on it. During the same try, ask them to hold a dead key, and to try a dead key that needs no Option (C4), and report both on the pull request.

**Setting.** In `crates/sdk/src/setting.rs`, append `option-key` to `settings()`: `ValueKind::Choice` of `characters` and `alt`, default `characters`, and bring the doc comment up to date. The kernel, the server's `setting.*` methods and the CLI work from the list and need no change. Update `crates/server/tests/dispatch/setting.rs`, which expects one record. Add `crates/steg/tests/cli_settings.rs` (if it already exists, add to it): `setting list`, `show`, `set` and `unset` against a real server.

**App.**
- New `crates/app/src/option_key.rs`, declared in `lib.rs`, shaped like `theme_setting.rs`: `NAME`, an `OptionKey` of `Characters` (the default, and what an unknown value counts as) and `Alt`, `from_wire`, `to_wire`, `told_by`.
- `crates/app/src/startup.rs`: replace the `setting.show` of `appearance` with one `setting.list`, the only read of settings at start, taking `appearance` and `option-key` from its records by name. A name not in the reply, or a refused call, counts as that setting's default. `Attached` carries both. If another work has already made the `setting.list` call, use it. The test servers in `startup.rs` answer `setting.list` instead of `setting.show`; the `Attached` built in `crates/app/src/window/attachment_tests/palette.rs` gains the field.
- `crates/app/src/window.rs`: keep the value beside `theme_setting`, set it from `Attached` (so a reconnection gets the server's value) and from `setting.changed` in `apply_client_event`.
- If `keep-settings-in-a-python-config` is already built and its `steg.Config` names each setting, add `option_key` to it.

**Keys.** `key_to_bytes` takes the `OptionKey`. A printable key is one character, or `space`. With Option and not Ctrl: under `Characters` return `None`, so `on_key_down` leaves the key to macOS's input method and the text comes back through `replace_text_in_range`; under `Alt` send `ESC` and the key's own character, upper case for a letter with Shift, and a space for `space`. Everything else is unchanged under both values. Pass the value from every caller in `window.rs`: `Phase::type_key` (both branches), `key_bytes_for_model`, `Typed::into_bytes` (keys held while a pane is not ready) and the scroll-to-arrow translation. Change the existing `type_key` tests mechanically. Rewrite the module doc and the step list on `key_to_bytes` that say Option always sends Escape, and the test rows that expect it, for R2 to R5. `action_for` still runs before `key_to_bytes`.

If `press-shift-return-and-other-exact-keys` has already changed `key_to_bytes`, keep its outcomes.

## Done when

- A person has typed Option-3 (`#`, UK layout), Shift-3 (`£`, UK), Option-3 (`£`, US), Option-E E, Option-U U and Option-N N at a prompt in the built app; each character arrives once, nothing arrives after Option-E alone, and the pull request says what arrived (R2, R3).
- `steg setting list`, `show`, `set` and `unset` work for `option-key` against a real server, its default is `characters`, and an unknown value exits non-zero and changes nothing (R1).
- Tests in `keys.rs` show Option, with and without Shift, and Option-Space send no bytes under `characters`, and a window test shows text handed to the input handler is sent once with no Escape (R2).
- Tests in `keys.rs` cover a letter, a letter with Shift, a digit, a punctuation key, Space and Option-E under `alt` (R4).
- The named-key table in `keys.rs` passes under both values, with `ESC b`, `ESC f`, `ESC DEL` and `CSI Z` (R5).
- Window tests show a `setting.changed` while attached changes what a following key sends, keys held for a pane not yet ready follow the value, and a reattach with `alt` uses `alt`; a test in `startup.rs` shows one `setting.list` gives both settings, and covers a refusal and a reply without the name (R6).
- `just check` passes.
