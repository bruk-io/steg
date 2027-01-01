---
kind: plan
---
# Plan: Option characters and the usual Mac editing keys work in a pane

## Files that change

- crates/sdk/src/setting.rs
- crates/server/tests/dispatch/setting.rs
- crates/steg/tests/cli_settings.rs (new)
- crates/app/src/option_key.rs (new)
- crates/app/src/lib.rs
- crates/app/src/keys.rs
- crates/app/src/startup.rs
- crates/app/src/window.rs
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/theme.rs
- crates/app/src/window/attachment_tests/palette/option_key.rs (new)
- crates/app/src/window/attachment_tests/palette/scroll_keys.rs
- crates/app/scenarios/theme.toml
- crates/app/scenarios/theme-dark.toml
- crates/app/scenarios/palette-actions.toml
- crates/app/scenarios/palette-actions-listed.toml
- crates/app/scenarios/option-key.toml (new)
- crates/server/src/zsh/zshenv
- crates/server/tests/zsh.rs
- crates/server/tests/line_keys.rs (new)

## Order of work

Nothing has to land first, and no decision record changes. Each step is one change a person can try. Step 1 comes first because it starts with the live try the spec's C3 asks for. Steps 3 and 4 do not depend on steps 1 and 2.

What neighbouring specs share, and who owns it:

- **What Option sends, and Cmd-Left, Cmd-Right and Cmd-Backspace** belong to this work. `press-shift-return-and-other-exact-keys` R8 ends this spec's R5 and adds the protocol on top, in the same `key_to_bytes`. Whichever is built second keeps the other's outcomes.
- **The settings registry and the palette's steps** have no single owner. `choose-the-terminal-font-and-text-size`, `choose-terminal-colour-themes`, `keep-more-scrollback` and `turn-off-programs-copying-to-the-clipboard` each add entries. This plan adds one entry, and owns two things the others use. The window reads every setting at start with one `setting.list` (step 1). The palette has one step for a setting with a fixed list of choices (step 2): `be-told-when-a-pane-needs-you` (pull request 465), `turn-off-programs-copying-to-the-clipboard` (pull request 476) and `put-the-bar-on-the-side` (pull request 477) add rows to it and build no second one. Whichever is second rebases and corrects the row counts.
- **The config file** belongs to `keep-settings-in-a-python-config`, written over the registry. If it is already built and its `steg.Config` names each setting, `option_key` is added to it in step 1.
- **Which keys are bound** belongs to `bind-your-own-keys`. `action_for` still runs before `key_to_bytes`, so a key a person binds never reaches the new bytes.
- **`crates/server/src/zsh/zshenv`** is added to by several specs (marks, prompt reports). Step 4 adds one function of its own and leaves the others alone.

### Step 1: The `option-key` setting, and Option types characters
- delivers: R1, R2, R3, R4, R5, R6

**First, the live try (C3).** Make `key_to_bytes` in `crates/app/src/keys.rs` return `None` for Option with a printable key, build with `just build-app`, and have a person type Option-3 and then Option-E E at a shell prompt. If the characters do not arrive, or `é` does not arrive once, stop and tell the owner: the spec's design is wrong and the rest of this step must not be built on it.

**Setting.** In `crates/sdk/src/setting.rs`, append `option-key` after the entries there: `ValueKind::Choice` of `characters` and `alt`, default `characters`. Bring the doc comment on `settings()` up to date. The kernel, the server's `setting.*` methods and the CLI work from the list and need no change. `crates/server/tests/dispatch/setting.rs` expects one record today and is updated. New `crates/steg/tests/cli_settings.rs` runs `setting list`, `show`, `set` and `unset` against a real server; `choose-the-terminal-font-and-text-size` plans a file of the same name, so the second to be built adds to it.

**App.** New `crates/app/src/option_key.rs`, declared in `lib.rs` and shaped like `theme_setting.rs`: `NAME`, an `OptionKey` of `Characters` (the default, and what an unknown value counts as) and `Alt`, `from_wire`, `to_wire` and `told_by`. `startup.rs` replaces its `setting.show` of `appearance` with one `setting.list`, the only read of settings at start: `appearance` and `option-key` are taken from its records by name, and a setting added later is read from the same reply with no call of its own. A name that is not in the reply, or a refused call, counts as that setting's default in the app (`Characters` here). `Attached` carries both. If another work has made the `setting.list` call by then, use it. The test servers in `startup.rs` answer `setting.list` in place of `setting.show`, and the `Attached` built in `attachment_tests/palette.rs` gains the field. `window.rs` keeps it beside `theme_setting`, sets it from `Attached` (so a reconnection gets the server's value) and from `setting.changed` in `apply_client_event`.

**Keys.** `key_to_bytes` takes the `OptionKey`. A printable key is one character, or `space`. With Option and not Ctrl:

- under `Characters` it returns `None`, so `on_key_down` leaves the key to macOS's input method, and the character or composed text comes back through `replace_text_in_range`;
- under `Alt` it sends `ESC` and the key's own character, upper case for a letter with Shift, and a space for `space`.

Everything else is unchanged under both values. Its callers in `window.rs` pass the value: `Phase::type_key` (both branches), `key_bytes_for_model`, `Typed::into_bytes` for keys held while a pane is not ready, and the scroll-to-arrow translation. The existing tests that call `type_key` change mechanically.

Rewrite the module doc and the step list on `key_to_bytes` that say Option always sends Escape, and the test rows that expect it, for R2 to R5.

As built: `window.rs` keeps the value in `Attachment`, not beside `theme_setting` on `AppWindow`, because `type_key` and the replay of held keys are the attachment's own and would otherwise have the value threaded through the reconciliation path. The scroll-to-arrow translation passes the default: an arrow with no modifier means the same under both values. `cursor-animation`, added since, is read from the same `setting.list`. The window tests of typing are in `attachment_tests/palette/option_key.rs`, which step 2 adds to, and the one of held keys is in `window.rs`.

To try it: restart the server, type `#` with Option-3 on a UK layout and `é` with Option-E E, then `steg setting set option-key --value alt` and press Option-B at a prompt with the window still open.

### Step 2: The palette shows and changes the setting
- delivers: R7

In `crates/app/src/actions.rs`, add `Action::SetOptionKey`, listed after the other settings as "Settings: Option key…", with no key. In `palette.rs`, add one step for a setting with a fixed list of choices, shaped as `Step::Theme`: it is given the setting's name, its chip title, its rows (each a title and a wire value) and the value in force, and has its `Listed` and `Choice` variants, "current" on the row in force, the empty result and the refusal. Nothing in it names `option-key`. Use it for `option-key`, with the rows "Characters" and "Alt", and show the value at the far end of the action's row (`value_of`). The theme's step is left as it is. In `window.rs`, `run` opens the step and choosing sends `setting.set` with the step's name and the row's value, as `send_theme` does: the palette closes on the answer or says the refusal. Nothing is added to `steg-ui`.

`>settings` gains a row, after Theme, so Return there still opens the theme. Raise the counts in `theme.toml`, `theme-dark.toml`, `palette-actions.toml`, `palette-actions-listed.toml`, the list in the tests of `actions.rs`, and any count in `attachment_tests/palette/theme.rs`. Add `attachment_tests/palette/option_key.rs`, registered in `attachment_tests/palette.rs`, and `crates/app/scenarios/option-key.toml`, with stills of `>settings` and of the step.

The design's Settings card (`States.dc.html`, "07 Settings", as the spec quotes it from `design/canvas/gen_system.py`) gives the row, the value on the right, and Return opening a step. It draws no Option key row.

**Built by earlier work (2027-01-01).** Pull request 557 built this step together with the cursor animation setting. `crates/app/scenarios/palette-parity.toml` takes the stills of `>settings` and of the step, so there is no `option-key.toml`. Task 02 adds only the test of the "current" note, and moves that note's choice out of the row drawing into `value_note` in `crates/app/src/palette.rs` so that it can be tested.

### Step 3: Cmd-Left and Cmd-Right move to the ends of the line
- delivers: R8, R9

In `keys.rs`, before rule 1 drops every Cmd key, handle Cmd with no Shift, Ctrl or Option (and no `function`) on `left` and `right`. `key_to_bytes` also takes whether the pane is on the alternate screen: on the main screen send `0x01` and `0x05`; on the alternate screen send what bare `home` and `end` send, honouring application cursor keys. `key_bytes_for_model` passes `model.alternate_screen()`. Where there is no model yet, `type_key` passes `false`. Cmd with any further modifier still sends nothing.

New `crates/server/tests/line_keys.rs`, using `support/zsh.rs`: in a real server with a throwaway home, type a line, send Left a few times, send `0x01` or `0x05`, type a mark, run the line and read what it wrote. Run it in the zsh steg starts, with an empty `.zshrc`, and in `/bin/bash` started from that shell with the same throwaway home.

To try it: at a prompt, type a line and press Cmd-Left and Cmd-Right.

As built: the wheel's arrow keys, which are sent only on the alternate screen, pass `true` for it. A bare arrow means the same on both screens. The window tests are in `attachment_tests/palette/scroll_keys.rs`, which has the harness for a pane on the alternate screen.

### Step 4: Cmd-Backspace deletes to the start of the line
- delivers: R10, R11, R12, R13

This plans the safer behaviour C1 requires. The owner has not decided C1.

In `keys.rs`, Cmd alone with `backspace` sends `0x18 0x7f` on the main screen and nothing on the alternate screen. Ctrl-U is never sent for it. On the alternate screen `type_key` then returns `false`, as every Cmd key does today; a key held for a pane not yet ready and replayed onto the alternate screen sends no bytes. Correct the comment in `type_key` that says the modes never change whether a key means any bytes, the module doc and the rule that says Cmd is never sent.

In `crates/server/src/zsh/zshenv`, inside the `interactive` block, add a function to `precmd_functions` after `_steg_precmd`. It runs once, before the first prompt and so after the person's files: for each of the `emacs` and `viins` keymaps, where `^X^?` is `undefined-key`, it binds `backward-kill-line`; then it takes itself out of `precmd_functions`. It runs under `emulate -L zsh`, so the person's options do not change it.

Extend `crates/server/tests/line_keys.rs` for zsh in emacs and in `bindkey -v`, and for bash, with the cursor mid-line. Extend `crates/server/tests/zsh.rs` for a `.zshrc` that binds Ctrl-X Delete itself, and compare `bindkey -L` of each keymap with steg's part and with it blocked (the `blocked` helper there).

To try it: restart the server, open a new shell pane, type a line, move to its middle and press Cmd-Backspace. Then try it in the programs you use, Claude Code among them, for C1.

## Risks

- **Step 1 is the riskiest.** It rests on macOS composing a key the app leaves to it, which no test can show (C3). The pinned GPUI's `handle_key_event` offers an unhandled key to the input method, so it should. A held dead key may repeat the bare accent: there GPUI inserts `key_char` itself when press-and-hold is off. Try holding one, and report it.
- **C5.** The default changes what Option does for someone who relies on Alt, until they choose `alt`, and again after each server restart.
- **C6.** Nothing shows after Option-E until the next key. Not addressed.
- **C4.** A dead key with no Option may not compose today. Step 1 does not touch it. Try it during the live try and report what happens.
- **C1.** In a program that does not bind Ctrl-X Delete, Cmd-Backspace may do something of that program's own. Not tried.
- **C2.** With zsh's vi bindings, Cmd-Left and Cmd-Right insert a control character. Step 3 leaves that as the spec has it.
- **The person's zsh.** A configuration that replaces `precmd_functions` drops the binding, as it drops the command status today. A running server keeps the old `zshenv` until restarted.
- The value must reach every place a key becomes bytes. A missed one, such as the replay of held keys, would send Escape while the setting says characters; the step 1 tests cover the replay.

## Proof

- **R1:** a test in `crates/sdk/src/setting.rs` of the choice and its default; `crates/steg/tests/cli_settings.rs` runs `setting list`, `show`, `set` and `unset` against a real server, and an unknown value exits non-zero and changes nothing.
- **R2:** tests in `keys.rs` that Option, with and without Shift, and Option-Space map to no bytes under `characters`; a window test that the character handed to the input handler is sent once with no Escape. A person types `#` with Option-3 and `£` with Shift-3 on a UK layout, and `£` with Option-3 on a US one, and the pull request says what arrived.
- **R3:** a person types Option-E E, Option-U U and Option-N N at a prompt in the built app and gets `é`, `ü`, `ñ` once each, and nothing after Option-E alone. No test stands in for this.
- **R4:** tests in `keys.rs` for a letter, a letter with Shift, a digit, a punctuation key, Space and Option-E under `alt`.
- **R5:** the named-key table in `keys.rs` run under both values, with `ESC b`, `ESC f`, `ESC DEL` and `CSI Z`.
- **R6:** a window test in `window.rs` that feeds `setting.changed` while attached and then types, and one that reattaches with `alt`; a test in `startup.rs` that one `setting.list` gives both `appearance` and `option-key`, and of a refusal and of a reply without the name.
- **R7:** `attachment_tests/palette/option_key.rs` for the row, its value, the step, each choice and a refusal; the stills of `option-key.toml`, looked at on the pull request.
- **R8:** tests in `keys.rs` of Cmd-Left and Cmd-Right on both screens with application cursor keys on and off.
- **R9:** `crates/server/tests/line_keys.rs` with a real `/bin/zsh` and `/bin/bash`.
- **R10:** `crates/server/tests/line_keys.rs`: zsh in emacs and vi insert bindings and bash, the text after the cursor left in place.
- **R11:** tests in `keys.rs` of Cmd-Backspace on both screens.
- **R12:** `crates/server/tests/zsh.rs`: a person's own binding is kept, and every other binding is the same with and without steg's part.
- **R13:** the existing tests of bound keys pass with their expectations unchanged; tests in `keys.rs` of each new Cmd key with Shift, Ctrl and Option added; a window test that none of the three reaches a pane while the palette or the find field is open.
- Every step ends with `just check`.
