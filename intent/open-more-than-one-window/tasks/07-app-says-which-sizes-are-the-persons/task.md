---
kind: task
step: 7
delivers: [R11, R13, R14]
depends: [03-open-a-further-window, 06-server-tells-a-redraw-from-a-resize]
size: 5
---
# Task: The app says which sizes are the person's

## What to build

Step 7 of `intent/open-more-than-one-window/plan.md`, delivering R11, R13 and R14 of its spec. The `follow` flag comes from task `06-server-tells-a-redraw-from-a-resize`, and further windows from task `03-open-a-further-window`.

It is a 5 because which declaration is the person's depends on the order of events in `crates/app/src/window.rs` (window resize, redraw, divider drag), and an older server must still work. It is not split: with only some declarations marked, the sizes stay wrong.

- `crates/app/src/startup.rs` asks `api.show` for `tab.declare-size` and notes whether it lists `follow`. A server without the flag refuses an unknown parameter, so the app sends none to it and sizes its panes as today.
- `crates/app/src/client.rs`: the two declare commands carry `follow`.
- `window.rs`: `declare_sizes_for_layout` follows by default, at attach, on a tree event, a tab switch and any later redraw (font, bar, fill). It is the person's in two places only:
  - `on_resize`, when the viewport's size differs from the last one seen. It then sends every pane's and the tab's size, changed or not, so that a resize of less than a cell still takes the size. A move sends nothing new. The app itself never resizes its window today; code that later grows one must record the size it asked for, so that change follows.
  - A divider drag, in `drive_drag`: before the first `pane.resize` of a drag it declares all its sizes as the person's, on the same connection and so ahead of the request, and only then works out `by` from the tab size it declared. A click on a border that moves nothing declares nothing.
- `crates/app/src/size.rs` gains the "send regardless" case.
- Keys, paste, clicks and wheel turns reported to a program already count, through `note_input`.

Tests, in `crates/app/src/window/attachment_tests/two_windows.rs`: commit the two checks task 06 ran on its scratch commit (recorded on its pull request), now passing, and add one case each for split, close, tab switch, moved divider, ended pane, a command-line split, opening a window and showing a shared session. For font, text size, line height and the bar, a case for each that is on `main` when this is built; otherwise the intent that adds it does. For R11, two sizes, the program's size read after a key in each and after a resize of each, including one of less than a cell.

To try it by hand: two windows of different sizes on one session, type in one and then the other.

## Done when

- The program's size is that of the window most recently typed in or resized, including after a resize of less than a cell.
- A redraw for each change listed above leaves every terminal following the window it followed before.
- A divider dragged in one window ends where it was dropped, with a smaller or larger window open on the same session, including one that had the size before the drag, and each program's size matches a window's layout.
- Against a server that does not list `follow`, the app sends no such parameter and sizes its panes as before.
- Task 06's two checks are committed and pass.
- `two_windows.rs`: closing the window last typed in, and switching it to another session, each give the program the remaining window's size with nothing typed or resized (R15, which task 06 delivers and proves only with raw clients).
- The pull request says a person still has to see the other window draw the size from its top left, unscaled.
- `just check` passes.
