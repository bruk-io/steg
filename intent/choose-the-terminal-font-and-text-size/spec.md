---
kind: spec
---
# Spec: A person can choose the terminal's font and make the text larger or smaller

## Requirements

None of these ends a requirement in force in an intent's spec. Together they build doc-10 R23, which nothing builds today, using doc-10 R80. The font settings that `a-window-to-work-in` left open (its Q7) are built here. No decision record needs changing: decision-9 (an override lasts for this run of the server) and decision-6 (the latest client sets a terminal's size) hold as written.

### R1: The server remembers five terminal font settings

`setting list` and `setting show` report `font`, `font-size`, `line-height`, `ligatures` and `font-fallbacks`, and `setting set` and `setting unset` change them, through the API and so through the CLI.

| Name | Value | With nothing chosen and nothing in the config |
|---|---|---|
| `font` | `auto`, or one font family's name | `auto`: steg's own list, JetBrains Mono, then SF Mono, then Menlo |
| `font-size` | a whole number of pixels, 6 to 72 | `13` |
| `line-height` | `auto`, or a whole number of pixels, 6 to 144 | `auto` (R6) |
| `ligatures` | `on` or `off` | `off` |
| `font-fallbacks` | family names separated by commas, in order, or empty | empty |

### R2: A value that cannot be a setting's value is refused and changes nothing

Refused: a size or line height that is not a whole number in R1's range, a `ligatures` value other than `on` or `off`, an empty `font`, and a `font` or `font-fallbacks` value longer than 256 bytes or holding a control character. The server does not check that a family is installed.

### R3: With nothing chosen and nothing in the config, the terminal is drawn as it is today

The same family, 13px in lines of 20px, ligatures off, the same fallbacks, and so the same rows and columns in the same window. No config file is needed (doc-10 R22). `drawing-defects-seen-on-first-use.R4` stays in force.

### R4: A chosen value is drawn in every open window at once

Whether set from the palette or the CLI, with no restart. A window opened later, on the same server, draws with it too. Stopping the server forgets what was chosen, leaving the config file's value, or the default when the file names none (`keep-settings-in-a-python-config`).

### R5: A chosen font that the window cannot use leaves the font it is drawing with

A window can use a family that is installed and monospaced, which it judges by measuring the font, not by its name. For any other name it keeps the family it was drawing with, or steg's own list if it has just opened, and the other four settings still apply. A name is only matched against installed families: it is never treated as a path or used to load a file. The "Settings: Terminal font…" row then shows the chosen name followed by ", not usable".

### R6: An automatic line height follows the text size

With `line-height` at `auto`, a line is the size times 20/13, to the nearest pixel: 20px at 13px. A chosen line height is used as given, except that a line is never drawn shorter than the text size.

### R7: Ligatures are drawn when turned on, and cells stay on the grid

With `ligatures` on, the font's standard and contextual ligatures are drawn. Every character outside a ligature stays in its own column.

### R8: Chosen fallback fonts are used, in order, for characters the font lacks

They come before steg's own list, which stays as the last resort. A name that is not installed is skipped and the rest are used. A fallback need not be monospaced, and does not change the size of a cell.

### R9: A change in the number of cells is told to the programs in the panes

Each running pane the window draws is told its new rows and columns, as for a window resize, and a pane in another tab when it is next drawn. A pane that would be smaller than 20 columns by 4 rows keeps its last size and is drawn cropped (doc-15 R100).

### R10: Cmd-plus and Cmd-minus change the text size by one pixel

Cmd-= and Cmd-+ make it larger, Cmd-- smaller, by setting `font-size`, so every window follows and the CLI reads the new value. N presses, however quick, and a held key, move it N steps. At 6 or 72 a press does nothing. None of these keys reaches a program.

### R11: Cmd-0 returns the text to steg's default size

It unsets `font-size`, so the size is the config file's, or 13px when the file names none, whatever was chosen before. What `unset` returns to is `keep-settings-in-a-python-config.R6` (pull request #439). It leaves the other four settings alone.

### R12: The palette lists the five settings, each with its value

Under `>settings` (Cmd-comma), beside "Settings: Theme…": "Settings: Terminal font…", "Settings: Text size…", "Settings: Line height…", "Settings: Ligatures…" and "Settings: Fallback fonts…". The font row's value is the family drawn and the size, as in "JetBrains Mono 13". All five are there with no session open.

### R13: Return on a font setting opens a second step that sets it

The step works as "Settings: Theme…" does (`a-window-to-work-in.R61`): the setting's name as a chip, the value in force marked "current", typing narrows the rows, and Return or a click sets it and closes the palette when the server has answered. A refusal is said in the step, and nothing typed reaches a program.

| Setting | Rows |
|---|---|
| Terminal font | "steg's own", then each installed monospaced family, and no other |
| Text size | 6 to 72 |
| Line height | "Automatic", then 6 to 144 |
| Ligatures | "Off", "On" |
| Fallback fonts | "None", then each installed family. A chosen one shows its place in the order; Return on it removes it, and on another adds it at the end |

### R14: The palette lists the three size actions with their keys

The list of actions has "Text: Larger" with ⌘=, "Text: Smaller" with ⌘- and "Text: Default size" with ⌘0, searchable by title, as `a-window-to-work-in.R36` lists every action that has a key (doc-10 R21). Running one does what its key does (R10, R11) and closes the palette. Cmd-+ is a second key of "Text: Larger", not an action of its own.

## Design

**The list of settings** (`crates/sdk/src/setting.rs`). Five entries after `appearance`. `font-size` is `Integer`; `ligatures` is `Choice` of `on` and `off`; `font`, `line-height` and `font-fallbacks` are `Text`, since `auto` and a list fit no other kind. `font` and `font-size` are the names the design's mock config file uses (`project/App.dc.html`, `steg.font`, `steg.font_size`), written as the registry writes names.

**Checking a value** (`crates/kernel/src/setting.rs`). `accepts` checks only the kind today, so it takes any whole number. The ranges and the text limits of R2 are added there, by name. This matters beyond tidiness: `size::grid_size` in `crates/app/src/size.rs` panics on a cell of zero size. `crates/server/src/dispatch/setting.rs` and the CLI need no new verb: both are generic over the list.

**Reading and following** (`crates/app/src/startup.rs`, `window.rs`, and a new `crates/app/src/font_setting.rs` (new), shaped like `theme_setting.rs`). Startup reads the values before the first size is declared, so a pane is not sized twice. The window follows `setting.changed`, and falls back to the reply for a server that sends none, as for the theme. A test ties the registry's default size to `foundations::TERMINAL.size`.

**Measuring and drawing** (`crates/app/src/metrics.rs`, `terminal_element.rs`). `CellMetrics` is measured once today, from `foundations`, and copied into each pane. It takes the chosen family, size, line height, ligatures and fallbacks instead, and is measured again on a change. Both `terminal_font` functions and every other reader of `foundations::TERMINAL` or `FONT_TERMINAL` in these files read from it, so what is measured and what is painted cannot differ. The row cache is cleared on a change. The new metrics then go through `declare_drawn_sizes`, the same path as a window resize. `foundations` is not edited: it stays the design's values and the defaults (doc-17 R120 is about components, which are unchanged).

**Keys** (`crates/app/src/actions.rs`). Three actions that hold Cmd, each with its title (R14): `text.larger` (Cmd-= and Cmd-+), `text.smaller` and `text.default-size`. The names follow the list of `bind-your-own-keys` (pull request #440), which owns the list of actions, and a person can bind them like any other. The window counts from the last size it sent, not the last it was told, so quick presses add up. `cmd-0` is free: the table's digits are 1 to 9.

**Palette** (`crates/app/src/palette.rs`). The design's settings card (`project/States.dc.html`) draws the "Settings: Terminal font" row with "JetBrains Mono 13", and says Return "opens a follow-up step with the choices". Each step is one more of the existing kind, with no new component. `a-window-to-work-in.R61` says the theme is "the only setting for now" and that the footer reads "1 action": the count now follows the rows listed. R61 otherwise stands.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| With nothing chosen, the terminal looks as it does now, and works with no config file (doc-10 R22). | R3 |
| Ligatures stay off until a person turns them on (`intent/drawing-defects-seen-on-first-use`). | R1, R3, R7 |
| There is no settings window: a setting is changed from the palette and applies at once (doc-10 R80). | R4, R12, R13 |
| Steg never writes to the config file (doc-10 R80, decision-9). | R1: the values are held by the server only |
| A choice made in the window can also be made through the API and the CLI (doc-1). | R1, R10, R11 |
| No visual value is invented where the design is silent. | Not met in full: see C2 |

## Open questions from intent

The owner has asked for the intent's recommendation to be taken where there is one. He has not confirmed any of these answers.

### Q1: Does Cmd-plus change one pane, one window, or the setting itself?
- answer: answered

The setting itself, from the intent's recommendation; not confirmed by the owner (R10, R11).

### Q2: What happens when the chosen font is not installed, or is not monospaced?
- answer: answered

The palette offers only installed monospaced fonts, and a name from the CLI that the window cannot use leaves the current font and says so, from the intent's recommendation; not confirmed by the owner (R5, R13). Where it says so is not in the intent: see C1.

### Q3: Is it enough that the choice is lost when the server stops?
- answer: answered

Yes, from the intent's recommendation and decision-9; not confirmed by the owner (R4).

### Q4: Are the three size keys wanted, given that no requirement asks for them?
- answer: answered

Yes, from the intent's recommendation; not confirmed by the owner (R10, R11).

### Q5: Does the design need a drawing before this is built?
- answer: answered

No: the follow-up step the design describes is used and nothing new is drawn, from the intent's recommendation; not confirmed by the owner (R13).

### Q6: Does this take over the font settings that `a-window-to-work-in` left open?
- answer: answered

Yes, from the intent's recommendation; not confirmed by the owner.

## Areas of concern

### C1: The CLI reads back a font that is not on screen
- owner: Bruk

The server draws nothing, so `setting set font` succeeds for any well-formed name and `setting show` reads it back, while the window draws another font (R5). Only the palette says so: a script or an agent cannot tell. Two windows can also differ, one keeping an earlier choice and one newly opened using steg's own list. Proposed: accept this for now. Telling the CLI would need windows to report back to the server, which nothing does today.

### C2: Values and words that the design does not give
- owner: Bruk

The design is silent on all of these, and the feature cannot be built without them: the range 6 to 72 for size and 6 to 144 for line height, the step of 1px, the 20/13 line height (taken from the ratio of the design's `terminal` value, 13px in 20px), the floor in R6, the four row titles it does not draw, the three action titles of R14, the words "steg's own", "Automatic", "None" and ", not usable", and how a list of fallbacks is picked in a step. Proposed: take them as written here, and change any of them after trying the build.

### C3: Larger text may drop the oldest scrollback
- owner: Bruk

Larger text gives a pane fewer columns. Lines that wrap again take more rows, and history is limited by rows (doc-9 R15, 10,000 lines), so the oldest may be dropped and Cmd-0 would not bring them back. Narrowing the window does the same today. This has not been tried: whether the engine drops lines on a resize is not confirmed. Meanwhile a font change may do to a pane only what a window resize to the same rows and columns does (R9). Proposed: the plan measures it with a full history, and if lines are lost the owner decides whether that is acceptable.

### C4: A program in a pane can change how every pane looks
- owner: Bruk

Anything that can reach the CLI can set these, as it can set the theme today: text can be made very small or very large, and ligatures or fallback fonts can change how characters on screen read. Meanwhile the limits are: only fonts already installed, a name is never treated as a path or used to load a file (R5), sizes are bounded (R2), and the palette shows every value (R12). Proposed: no further guard.

### C5: With two windows on one session, a font change can move which one sets the size
- owner: Bruk

Declaring a size makes a client the most recently active one (`Tree::declare_size` in `crates/kernel/src/tree.rs`). A change makes every window declare again, so where two show one session at different sizes, whichever declares last sets the terminal's size, though nobody touched it. Typing in the other puts it right (doc-15 R91). Proposed: leave it to `open-more-than-one-window`, whose R13 (pull request #434) says a change of font, text size or line height does not take the size.
