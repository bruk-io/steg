---
kind: task
step: 4
delivers: [R12, R13, R15]
depends: [03-window-looks-keys-up]
size: 2
---
# Task: Quit and its menu item follow the key in force

## What to build

The part of plan step 4 that makes quitting follow its binding (R15, and R12 for the app's menu). The other places a key is shown are task 04.

- `crates/app/src/application.rs` starts with the shipped quit key and gains a function that `window.rs` calls when keys arrive: `cx.clear_key_bindings()`, `bind_keys` for each key in force for `app.quit` and for `window.new`, in the config's order, and `set_menus` again with both items.
- `open-more-than-one-window` comes first in the build order: its task 03 binds `cmd-shift-n` to `NewWindow` through GPUI, adds the "New window" menu item and makes the key work with no window open, and its task 04 ignores a held key there. Keep all of that: clearing the bindings without binding `window.new` again would lose it. Check that nothing else in the app binds keys through GPUI before clearing them all, and bind again whatever does.
- Each chord goes through task 03's US table before its binding is made, so `cmd-shift-[` is bound as `cmd-{`: macOS reports that press as key `{` with no shift (`gpui_macos/src/events.rs`), and `Keystroke::should_match` would not match a binding parsed from `cmd-shift-[`.
- GPUI's macOS menu takes its key from an action's first binding (`gpui_macos/src/platform.rs`), which is R12's first key. For a shifted punctuation mark or digit the menu therefore shows the typed character with no Shift sign. The plan accepts that as a named risk.
- With no quit key the menu item stays and works.
- A reload with no window open does not reach the app; the plan does not cover it, so add nothing for it.

Requirements named here are in `intent/bind-your-own-keys/spec.md`; this is from `plan.md` in the same folder. The plan says nothing in this intent starts before `keep-settings-in-a-python-config` is built (spec C5); steps 1 to 4 read nothing of it and start earlier only if the owner says so.

## Done when

- `application.rs` tests with no window: a rebound quit key quits and the old one does not; a shifted one is matched against the keystroke macOS sends (key `{`, no shift), never a simulated `cmd-shift-[`; with no key the menu item stays and quits.
- With no window open, a rebound `window.new` key opens a window, the old key does not, and the menu shows the new key; with no key the "New window" item stays and works.
- With the shipped keys Cmd-Q quits, Shift-Cmd-N opens a window and the menu reads as before.
- `just check` passes.
