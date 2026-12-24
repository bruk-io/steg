---
kind: task
step: 23
delivers: [R26, R27]
depends: [41-capture-in-dark]
size: 5
---
# Task: The sixteen terminal colours are the design's, in light and in dark

## What to build

One thing a person sees: `ls`, `git diff` and their prompt in the design's colours, readable in a light window and in a dark one, changing when macOS does.

Plan Step 23, all of it: read it first. It has the design, the limits and each test. In short:

- **sdk** (`crates/sdk/src/screen.rs`): `CellStyle` gains `fg_ansi`, `bg_ansi` and `underline_ansi`, optional, left out when empty. The RGB is still always sent.
- **kernel** (`crates/kernel/src/terminal.rs`): `resolved_cell_style` gives a number only for one of the sixteen that the program has not changed with OSC 4.
- **app** (`crates/app/src/terminal_element.rs`): a number is drawn from the theme's `ansi` (`crates/ui/src/foundations/generated.rs`, already the design's values), anything else from the RGB. `run_key` hashes the colours as resolved, the default text colour included.
- **server** (`crates/server/src/runtime/input.rs`): `heavy_style()` fills the new fields. `MAX_PAGE_ROWS` stays 128; measure the bytes of a full run again and correct its doc.

**The one thing not to get wrong:** a line shaped in one appearance must not be reused in the other.

**Screens over the frame limit.** The new fields make a screen's message a little larger. A live screen over the limit panics the pane's worker today (`run_tick`, `crates/server/src/pane.rs`), and a large display can reach it. That is being fixed separately: do not fix it here, and do not write code, tests or comments that say it cannot happen. This corrects the plan's risk, which calls ordinary screens far below the limit.

It is a 5 because it crosses three crates and the wire, with older apps and servers to keep working. It is not split: no part shows anything alone.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- The sdk, kernel and app tests the plan's Step 23 lists are there and pass, among them: an older server's style decodes with no numbers; an older app's `CellStyle` decodes the new message with the RGB intact; OSC 4 and OSC 104 on a colour already on the screen; live rows and a page of history.
- The pull request shows the cache-key test failing when the key is built from the sent RGB again.
- Stills from `terminal-colours-light.toml` and `terminal-colours-dark.toml`, the same program in each: the sixteen as text and as background, differing between the two; a 24-bit colour, one of the 240 and one changed with OSC 4, the same in both.
- The pull request states the plan's two limits: history already fetched keeps its colours after OSC 4 or 104, and trailing blank cells with a coloured background are not drawn.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: `ls -G` or `git diff`, then switching macOS between light and dark. A server already running must be restarted first, which ends its sessions, so they are told that and choose when.
