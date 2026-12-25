---
kind: task
step: 2
delivers: [R8]
size: 3
---
# Task: The palette moves the current pane's border

## What to build

Step 2 of the plan (spec R8). The palette lists "Pane: Move border left", "right", "up" and "down". Each moves a border of the current pane one cell that way: for left and right the border on its right, or on its left where it has none on the right; for up and down the border below it, or above it. With no border that way, or at the smallest pane, nothing is sent. None has a key.

- `crates/app/src/actions.rs`: `PaneAction::MoveBorder(Direction)` and four `TABLE` entries with `key: None`, in that order after "Pane: Go down". `PaneAction::repeats` is true for it. Update the table's length and `every_action_but_the_digits_is_listed_with_its_key`.
- `crates/app/src/divider.rs`: a pure function that finds the split a pane's border belongs to (`Layout::bordering_split`), and `Drag::nudge`, which moves `wanted` by one cell from where it now is, inside the same `limits` a drag uses.
- `crates/app/src/window.rs`, `act_on`: make or reuse `attachment.drag` with `is_held` false, nudge it and call `drive_drag`, so one `pane.resize` (with `direction` and `by`) is out at a time and presses made meanwhile add up.

No server, SDK or CLI change. If `crates/sdk/src/action.rs` (the list of action names from `bind-your-own-keys`) is on `main`, add `pane.move-border-left`, `-right`, `-up` and `-down` there with no key.

## Done when

- The palette lists the four actions after "Pane: Go down", with no key beside them.
- `divider.rs` tests cover the border chosen in nested layouts, no border that way, and the stop at the smallest pane.
- Window tests show each row's `pane.resize`, only one out at a time, presses made meanwhile adding up, and nothing sent with no border or at the limit.
- After a split, moving the border from the palette changes the pane's size as a second client reads it, and the pull request has a picture of before and after.
- `just check` passes.
