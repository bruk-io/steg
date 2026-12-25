---
kind: task
step: 1
delivers: [R4]
size: 3
---
# Task: The list of actions and the rules for keys, in the sdk

## What to build

Plan step 1. A new file `crates/sdk/src/action.rs`, with no I/O, exported from `crates/sdk/src/lib.rs`:

- The list of actions: name, title and shipped keys, in the order of `TABLE` in `crates/app/src/actions.rs`, then `palette.go-to`, `palette.actions`, `palette.settings` and `app.quit` with the keys `opened_by` in `palette.rs` and `application.rs` give them today. The nine `tab.show-n` have no title. Names are the ones in the spec's "Design". Take every entry in `TABLE` on the day it is built (29, so 33 actions, when this was cut). By the build order `open-more-than-one-window` is built first, so expect `window.new` ("Window: New", `cmd-shift-n`) among them. Keys are written in R3's form (`cmd-shift-[`, not `{`).
- A chord type: four modifiers and a key name. Reading a written key accepts exactly R3's forms, with modifiers in any order and `-` itself as a key (`cmd--`), and refuses a character only Shift types (`{`, `!`, `+`). Writing it gives one canonical order.
- A pure merge from a mapping of names to key lists, giving the keys in force, every error and every taken shipped key: replacement and empty lists (R1), a clash between two named actions (R6), a shipped key taken from an action not named (R7), an unknown name with its nearest names by edit distance written here (no new dependency), an unreadable key (R8), and R4: a bound key holds `cmd` or `ctrl` or is a function key, and a key for `pane.close`, `tab.close` or `session.end` holds `cmd`. All errors are collected. The same key listed twice for one action counts once.

Nothing calls the merge with a config yet: R1, R6, R7 and R8 are finished when a config reaches it (task 06). `boundaries.toml` needs no change. The app keeps its own table until task 03.

Requirements named here are in `intent/bind-your-own-keys/spec.md`; this is from `plan.md` in the same folder. The plan says nothing in this intent starts before `keep-settings-in-a-python-config` is built (spec C5); steps 1 to 4 read nothing of it and start earlier only if the owner says so.

## Done when

- `action.rs` holds every entry of the app's `TABLE` and the four others, with the keys the app gives them today, and does no I/O.
- Unit tests read each of R3's forms and refuse each character only Shift types, and accept `cmd--`.
- R4: `a`, `shift-a`, `enter`, `alt-b` and `tab` are refused for any action, `ctrl-w` and `f10` for each of the three that close or end, and `ctrl-k` and `f5` are accepted.
- Unit tests cover the merge with no mapping and with one action given one key, two and none; two actions on one key, `shift-cmd-d` against `cmd-shift-d`; a taken shipped key; an unknown name with its nearest names; and three errors reported together.
- `just check` passes.
