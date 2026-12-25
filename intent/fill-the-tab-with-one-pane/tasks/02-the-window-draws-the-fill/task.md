---
kind: task
step: 2
delivers: [R4, R5, R6, R7, R8, R9, R11]
depends: [01-the-server-keeps-the-fills-rules]
size: 5
---
# Task: The window draws the fill

## What to build

Step 2 of `intent/fill-the-tab-with-one-pane/plan.md`; the requirements are in `spec.md` beside it. App only. It is a 5 because `window.rs` asks for pane rectangles in several places, and one left on the split layout lets a press or wheel step reach a hidden pane (R11). It is not split: the pure functions alone show a person nothing, and drawing the fill without the input and size rules would break R11.

`crates/app/src/layout.rs`, two pure functions over the split layout, the content rectangle and the filled pane, if one is to be drawn:
- the drawn rectangles: all of `pane_rectangles`, or the one that `pane_rectangles` gives a layout of that leaf alone (a single leaf has no divider) (R4);
- the sized rectangles: every pane's share, with only the filled pane's replaced by its drawn rectangle (R8, R9).

`crates/app/src/window.rs`:
- `Attachment` keeps the tab's `zoomed`, set from the `TabRecord` in `switch_tab` and from `Attached`, which gains the field in `crates/app/src/startup.rs`. The first sizes declared at attach use the sized rectangles too.
- `handle_tree_event` passes `zoomed` from `tab.layout_changed` to `handle_layout_changed`, which drops it today. Write it wherever the layout's borders are taken: `attachment`, the followed `tabs` records and a `fresh` record still awaiting attaches. A change of `zoomed` alone leaves the leaves as they were and fetches nothing.
- One function says which fill is drawn: `zoomed` only when it equals `current_pane_for_display`. So an unanswered focus draws the split at once, a refused one draws the fill again, and a server that fills a pane that is not current draws the split (R11).
- Everything that asks where panes are drawn uses the drawn rectangles: `press`, the divider hit test, the pane under the pointer and `drag_past_edge`, `panes_in_layout_order` in `render`. `split_fits`, focus by direction, border dragging's own arithmetic and `smallest_window::with_panes` keep the split layout.
- `declare_sizes_for_layout` takes the sized rectangles. Hidden panes stay attached and are never detached (R7).
- One function is called whenever the drawn fill may have changed (the layout event, a focus request and its reply, a committed reconciliation, `switch_tab`). When panes are about to stop being drawn it releases their held buttons (`let_go`), ends a border drag, closes a find field on a hidden pane, and then declares sizes.

The design (decision-10, artifact version `1798168242-fe7a`, `project/Organisms.dc.html`, pane layout): "The active pane covers the tab. The others keep running and keep their shares for when it ends." It shows no motion for a fill, so add none. No ring or other mark for a hidden pane (area of concern C2).

Tests: unit tests in `layout.rs`; window tests in the new `crates/app/src/window/attachment_tests/palette/fill_tab.rs`, listed with the other modules in `crates/app/src/window/attachment_tests/palette.rs`.

A person can try it: with the window open, `steg pane set <pane> --zoomed` shows that one pane at once, and `--no-zoomed` or a focus key brings the split back. There is no button or palette action yet; that is the next task.

## Done when

- `layout.rs` tests show the filled pane's drawn rectangle equals a lone pane's, with no divider, and the sized rectangles keep every other share (R4, R8, R9).
- Window tests show only the filled pane is drawn and a drag where the border was sends nothing (R4).
- Window tests show the fill drawn after `tab.layout_changed`, and on attaching and switching to a tab whose record has `zoomed` (R5).
- Window tests show output for a hidden pane arrives, no detach is sent, and it is shown after restore (R7).
- Window tests show a fill declares nothing new for hidden panes, a resize during a fill declares their shares, and the filled pane declares the whole tab's size and its share again on restore (R8, R9).
- Window tests show keys, pasted text, wheel and press reach only the drawn pane, a held button is released when a fill hides its pane, and with `zoomed` naming a pane that is not current the split is drawn (R11).
- The pull request has a picture of a filled tab.
- `just check` passes.
