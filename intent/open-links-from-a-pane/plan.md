---
kind: plan
---
# Plan: A person can see and open links printed in a pane

An agent wrote this plan. Steps 1 to 3 and 5 need no design. Steps 4, 6 and 7 wait on the design drawing links (C4).

No decision record changes. Step 1 waits for `copy-a-wrapped-line-as-one-line` plan step 1, which owns the rule for whether a row wraps (`crates/kernel/src/wrap.rs`); this plan calls that function for every row boundary. `crates/kernel/src/link.rs` owns only the reading of links, and this plan adds nothing about wrapping to the wire. It draws no screen row differently from today until step 4.

## Files that change

- crates/kernel/src/link.rs (new)
- crates/kernel/src/lib.rs
- crates/kernel/src/terminal.rs
- crates/sdk/src/link.rs (new)
- crates/sdk/src/lib.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/tests.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/lookup.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/input.rs
- crates/server/src/pane.rs
- crates/server/tests/dispatch/api.rs
- crates/server/tests/pane_link.rs (new)
- crates/server/tests/kernel_link_time.rs (new)
- crates/steg/src/cli/output.rs
- crates/steg/tests/cli_pane_link.rs (new)
- docs/spec/doc-2 - Spec-CLI.md
- crates/app/src/lib.rs
- crates/app/src/link.rs (new)
- crates/app/src/mouse.rs
- crates/app/src/window.rs
- crates/app/src/terminal_element.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/link.rs (new)
- crates/ui/src/molecules/mod.rs
- crates/ui/src/molecules/link_address.rs (new)
- crates/app/examples/capture_scenario/scenario.rs
- crates/app/examples/capture_scenario/sampler.rs
- crates/app/scenarios/link-at-rest.toml (new)
- crates/app/scenarios/link-shown.toml (new)
- crates/app/scenarios/link-refused.toml (new)

## Order of work

### Step 1: `steg pane link` answers an OSC 8 link
- delivers: R1, R2, R6, R13

A person can try it: print an OSC 8 link in a pane and run `steg pane link --row <r> --column <c>`. The command is generated from the description; until step 2 it prints DEL, the C1 controls and the direction characters raw, and the pull request says so.

**Shapes**, `crates/sdk/src/link.rs`, exported from `lib.rs`, no I/O:

- `LinkAnswer`: no link, or a link with `address`, `kind` (OSC 8 or plain), `opens` and `cells`.
- `cells` is one entry to a row: `row` as a signed count of rows from the asked row, `start` and `end` columns (`end` one past the last). Counting from the asked row works for a screen row, a scrollback row and the alternate screen, where row identities name nothing.
- `is_openable(address) -> bool`: the whole of R6, on the address's bytes. `pane.link` uses it for `opens`; the window will call it again itself.

**Method**: `pane.link` in `description/methods/pane.rs`, shaped like `pane.find`: a target, `column` (required), and either `row` (a row of the screen) or `epoch` with `offset`. Both forms, neither, or half of the second is `bad_request`. It returns `Returns::Nested { of: "LinkAnswer" }`. Add it to the list and count in `methods/tests.rs`.

**Kernel**: `link.rs` reads the cells of the line around a row of the engine's `Point::Screen` rows, a cell at a time outward from the asked cell, crossing a row boundary only where the function in `wrap.rs` says the upper row wraps, never more than `LINK_CELLS` (65,536) cells a request. `Terminal::link_at` changes to take a row (screen or `RowId`) and a column and return `LinkAnswer`; its three tests move with it. For OSC 8 it takes the run of cells with the same address, stepping over the spacer cells of wide characters. A run that does not end inside the limit, or whose line starts above the oldest kept row, is no link: its cells would be partial. A cell outside the pane, a pruned row, an ended epoch and a `RowId` while the alternate screen is up are no link, not an error.

**Server**: the arms `pane.find` has. `dispatch/pane.rs` (the method list, the `match`, and a check of the parameters), `("pane.link", true)` in `DEFAULTABLE_METHODS` in `dispatch/lookup.rs`, `runtime/mod.rs`, a `link_and_dispatch` in `runtime/input.rs`, and `PaneCommand::Link` with a sender and timeout in `pane.rs`, answered whether or not the program runs. Give the new method its arm in `tests/dispatch/api.rs`.

**Measure**: `tests/kernel_link_time.rs`, on the pattern of `kernel_find_time.rs`: one request at the oldest and newest row of a full scrollback, and one on a wrapped line longer than the limit. Put the times on the pull request. If the far end costs enough to delay a pane's output noticeably, say so there.

### Step 2: the CLI's answer is safe to print, and doc-2 names it
- delivers: R5

A person can try it: print an OSC 8 link whose address holds U+202E, and see it as an escape in the output of `steg pane link`.

**CLI**: the command is generated. In `cli/output.rs`, when the reply is a `LinkAnswer`, write DEL, the C1 controls and U+061C, U+200E, U+200F, U+202A to U+202E and U+2066 to U+2069 as `\u` escapes. `serde_json` already escapes the C0 controls; the JSON parses to the same value. Other replies are left as they are.

**Document**: add `pane link` to "Verbs one noun owns" and to section 8's table in doc-2.

**Test**: `crates/steg/tests/cli_pane_link.rs` against a real server.

### Step 3: plain web addresses, wrapped ones included
- delivers: R3, R4

A person can try it with `steg pane link` on a printed URL, including a long one that wraps.

In `crates/kernel/src/link.rs`, when the asked cell has no OSC 8 address: read back and on from it, across rows as step 1 does, to the nearest terminator of R3 (a blank cell is a space), take the first `http://`, `https://` or `mailto:` in any case in that text, and trim the tail by R3's rules. The asked cell must fall inside what is left. The trailing trim counts brackets inside the address. If either end of the text is not reached within `LINK_CELLS`, or it reaches the oldest kept row while that row continues an earlier one, the answer is no link. The parsing is a plain function over characters and their cells, table tested without an engine.

### Step 4: an OSC 8 link looks like a link at rest
- delivers: R7

**Waits on C4.** Do not start until the design artifact draws it, and cite the passage.

`crates/app/src/terminal_element.rs` draws cells with `CellStyle::link` set as the design says. `link-at-rest.toml` prints an OSC 8 link among plain text. A colour or size the design names that `steg-ui` lacks is added from the design's export, by its name.

### Step 5: the capture runner holds Command and moves with no button
- delivers: R8

Groundwork for step 6's stills, with no change to the app. Add `command` on a mouse step, and a move with no button held (`button = "none"`), in `scenario.rs` and `sampler.rs`, with tests of the two new forms. It needs no design.

### Step 6: holding Command marks a link and shows its address
- delivers: R8

**Waits on C4**, for the marked link, the address and a refused address.

- `crates/app/src/link.rs` (new), pure: the state (nothing, asked, shown) with the pane, the cell, the tag and the marked rows' cells; which answer to drop; and the text shown for an address (non-printable ASCII escaped, a long one cut only after the host, so the host is whole, and whether it is refused). Refused is `steg_sdk::is_openable` applied by the window, not the reply's `opens`. The full address is kept beside the shown text.
- `crates/app/src/window.rs`: one `refresh_link`, safe to call again and again, from `on_mouse_move`, a new `on_modifiers_changed` listener, each screen update, a scroll, and `render` (layout and window activation). It asks only while Command is held, the pointer is over a pane's grid (by `mouse::pane_at_point`), the window is active and no palette, find field or held border is up. Ask by screen row on the live view and by `RowId` when scrolled back. One request is out at a time. An answer for a cell the pointer has left, or for rows that changed since the ask, is dropped. An error reply, as from a server without the method, marks nothing. Command let go, the pointer leaving the link, or a change to the marked rows clears it. A window that loses activation clears it, since it may not be told Command came up.
- `terminal_element.rs` marks exactly `cells`; `crates/ui/src/molecules/link_address.rs` (new) draws the address outside the grid, placed as the design says.
- Scenarios, using step 5: `link-shown.toml` and `link-refused.toml` hover only. No scenario releases a Command-click on a link, so none can open a browser.

### Step 7: Command-click opens the shown address
- delivers: R9, R10, R11, R12

**Waits on C4**, through step 6: it needs a shown address.

- A pure function in `crates/app/src/mouse.rs`, beside `decide`, takes the button, the modifiers, the cell and the shown link, and says whether this press is a link press: left button, Command, no Shift, on a cell of the shown link.
- `Phase::press` in `window.rs` asks it before `mouse_down_report_bytes`, which would otherwise send the press to the program. A click that only focuses a pane returns first, as now. A link press sends nothing and begins no selection (the press clears an old selection, as a left press does today), and is held in the pane's state.
- A move to another cell turns it back into the ordinary press: send the report for the original cell and modifiers, or begin the selection there, then handle the move as now.
- A release on the same cell sends the program nothing. If Command is still held, the address is shown and `is_openable` holds, ask `pane.link` for that cell once more, and open only if the reply's address equals the shown one. Asking again is needed because an OSC 8 address can change with no change to the cells the window holds. A further press, a lost activation or a closed pane drops the pending open.
- A forced release (focus moving, the pane going) of a held link press sends nothing: the program never had the press.
- Opening goes through a field on `AppWindow` holding the opener, `App::open_url` by default, so tests record it. No shell is involved.

## Risks

- **Step 7 is the riskiest.** It changes the press and release path every mouse gesture takes. A held link press that is forced out, or converted late, could leave a program with a release and no press, or the reverse.
- **C1.** R6 is what stands between printed text and `NSWorkspace`. It is one function, applied again in the window just before opening.
- **C2.** Asking again at release narrows, and does not close, the case of an address replaced just before a click.
- **C3.** Planned as the spec proposes: the CLI opens nothing, and there is no flag that does.
- **C4.** Three of the seven steps wait on it. Steps 1 to 3 give the CLI its half meanwhile.
- **C5.** A program loses Command-click on a shown link, as R11 requires.
- **C6.** The cell flag stays OSC 8 only; a plain address is found when asked.
- A stale wrap mark in the engine (`copy-a-wrapped-line-as-one-line` C1) that gets past `wrap.rs`, which asks for both marks, would join unrelated text into a plain address. The address shown is the one opened, so a person sees it first. Step 3 tests a wrapped row rewritten and erased, and reports a stale mark if it finds one.
- Deep scrollback: the engine's point lookup may walk the page list, once for every cell read. Step 1 measures it, and `keep-more-scrollback` would make the far end farther.
- Command held while moving asks the server for each new cell. One request at a time bounds it.
- The method list and count in `methods/tests.rs`, and doc-2's tables, are also changed by other intents that add methods; whichever merges second updates the count.

## Proof

`just check` passes on each step's pull request. The tests below are new.

- **R1:** `crates/server/tests/pane_link.rs`: each request form and each no-link case, on the live screen, in scrollback, on the alternate screen and on an ended pane.
- **R2:** kernel tests in `link.rs`: a link over two rows, two adjacent links, an OSC 8 link whose visible text is a different web address, one over wide characters; the two rows and adjacent cases again in `pane_link.rs`.
- **R3:** a table test in `crates/kernel/src/link.rs`, each rule with text before and after the address.
- **R4:** kernel tests in `link.rs`: asked at every cell of a wrapped address, rows split between scrollback and screen, a wide-character filler, a line break not joined, a line longer than `LINK_CELLS`, and a line whose start was pruned.
- **R5:** `crates/steg/tests/cli_pane_link.rs` against a real server: each kind of link, and an OSC 8 address holding DEL, a C1 control and U+202E, none of which appears raw in stdout; nothing is opened because the CLI has no opener.
- **R6:** a table test in `crates/sdk/src/link.rs` of every case R6 names, the 2,048-byte boundary included.
- **R7:** a still from `link-at-rest.toml`, compared with the design's passage.
- **R8:** unit tests in `crates/app/src/link.rs` of long, escaped and refused addresses; window tests in `palette/link.rs` that nothing is asked without Command and the mark clears in each case; stills from `link-shown.toml` and `link-refused.toml`.
- **R9:** `palette/link.rs` with a recording opener, one test for each condition, among them an address that changed between being shown and the button coming up, Command let go, Shift, and a focusing click.
- **R10:** `palette/link.rs`: output, attach, a plain click, a hover and a drag leave the recording opener empty; `pane_link.rs` and `cli_pane_link.rs` cover the method and command, which have no way to open.
- **R11:** `palette/link.rs` asserts the bytes sent: none for a release on the same cell (openable and refused), press then drag after moving, today's bytes for a Command-click off a link and before the address is shown, and none on a forced release.
- **R12:** the existing tests of scrolling and selection pass unchanged, and two new ones in `palette/link.rs`: a Command release on the link selects nothing, and a move away selects from the pressed cell.
- **R13:** review of the diff: `Screen`, `ScreenUpdate` and `Page` are unchanged; their round-trip tests in `crates/sdk/src/screen.rs` pass.
