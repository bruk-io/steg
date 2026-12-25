---
kind: spec
---
# Spec: A person can see and open links printed in a pane

## Requirements

Three words are used below. A **link** is an OSC 8 link or a plain web address. The **link's address** is what would be opened. The **shown address** is the one the window is displaying to the person at that moment (R8).

### R1: A client can ask the API for the link at a cell

A new method, `pane.link`, takes a column and either a row of the screen or a row's own identity (`epoch` and `offset`, as `pane.page` names a row), so rows of scrollback can be asked about too. Rows and columns are counted from 0. The answer holds the link's address, whether it is an OSC 8 link or a plain address, whether steg will open it (R6), and the cells the link covers. A cell with no link, a cell outside the pane, and a row that is gone answer that there is no link, not an error. A pane whose program has ended is answered the same way as a running one.

Checked by: server tests of each of these, on the live screen, in scrollback, on the alternate screen and on an ended pane.

### R2: An OSC 8 link answers with its own address and its own cells

The cells are the unbroken run around the asked cell that carries the same address, followed across soft wraps. Two different links side by side are two links. Where a cell is both an OSC 8 link and inside text that reads as a web address, the OSC 8 address is the answer.

Checked by: server tests of a link over two rows, of two adjacent links, and of an OSC 8 link whose visible text is a different web address.

### R3: A web address printed as plain text is a link

A plain address starts with `http://`, `https://` or `mailto:`, in any letter case. It ends before a space, a control character, `<`, `>`, `"`, a backtick or a box-drawing character. It does not include a trailing `.`, `,`, `;`, `:`, `!`, `?` or `'`, or a closing bracket that has no opening bracket inside the address. A bare host such as `www.example.com`, a bare email address and a file path are not links.

Checked by: a table test of these rules, each with the text before and after the address.

### R4: A plain address that wraps over rows is answered whole, or not at all

Asking at any of its cells answers the whole address and all of its cells, including when its first rows are in scrollback and its last on the screen, and when a wide character left a filler cell at the end of a row. Rows the program ended with a line break are not joined. The work done for one request has a fixed limit. When an address does not start and end inside what was read, the answer is that there is no link. Part of an address is never answered as if it were the whole.

Checked by: kernel tests of each case, and of a single wrapped line longer than the limit.

### R5: `steg pane link` prints the link at a cell

It takes the method's own flags, is generated from the description like every other command, and prints the reply as JSON. The output holds no raw control character and no raw character that changes text direction, whatever the address holds. The command opens nothing.

Checked by: a CLI test against a pane that printed each kind of link, and one with an OSC 8 address holding those characters.

### R6: steg opens only `http`, `https` and `mailto` addresses of a plain form

An address is openable only when all of these hold:

- its scheme is `http`, `https` or `mailto`, in any letter case;
- every byte is printable ASCII, 0x21 to 0x7E;
- it is at most 2,048 bytes;
- for `http` and `https`, it has `//` and a host, and the part before the first `/`, `?` or `#` after `//` holds no `@`, `\` or `%`.

Every other address is shown (R8) and never opened. The rule is one function in `steg-sdk`, so `pane.link` and the window apply the same one, and the window applies it itself and does not trust the server's answer to it.

Checked by: a table test of allowed and refused addresses, among them `file:`, `javascript:`, another app's scheme, `steg://`, user information before the host, a backslash before the host, control and bidirectional characters, and a non-ASCII host.

### R7: A cell of an OSC 8 link looks different from other text

This is at rest, with no key held. The look is the one the design artifact draws for it; see C4. A plain address is not marked at rest: it reads as an address already.

Checked by: a still of a pane with an OSC 8 link among plain text, compared with the design.

### R8: Holding Command over a link marks that link and shows its address

While Command is held and the pointer is over a cell of a link, the window marks that link's cells, all of them and no others, and shows the address it would open, outside the terminal's own grid. The address shown is exactly the string that would be opened. The host of an `http` or `https` address is always shown whole. An address too long to show is shortened only after the host. A character that is not printable ASCII is shown escaped. An address that R6 refuses is shown as one that will not be opened. The marking and the address go when Command is let go, when the pointer leaves the link, and when the cells under it change. Without Command the window asks nothing and shows nothing. The look is the design's; see C4.

Checked by: unit tests of what is shown for long, escaped and refused addresses, and stills of an openable and a refused link.

### R9: Command-click on a link opens the shown address in the person's browser

It opens when the left button goes down with Command on a link whose address is already shown, comes up on the same cell, and the address at that cell is still the shown one and passes R6. The address is handed to macOS as it is, never through a shell. If any of these does not hold, nothing opens. A first click that only moves focus to a pane stays only that (`a-window-to-work-in` R7). With Shift held the gesture selects, as today, and opens nothing.

Checked by: window tests with a recording opener, one for each condition, among them an address that changed between being shown and the button coming up.

### R10: Nothing but that gesture opens a link

Output arriving, attaching to a pane, a click without Command, pointing at a link, a drag, `pane.link` and `steg pane link` open nothing.

Checked by: window tests with a recording opener for each.

### R11: A program that asked for the mouse gets every gesture but the one that opens a link

- replaces: a-terminal-to-use-every-day.R5

A click, drag or wheel gesture over a pane with mouse reporting on reaches the program as the bytes its mode expects, in place of a local scroll or selection, unless Shift is held (R12). The one exception is a left press with Command on a link whose address is shown: if the button comes up on the same cell, the program receives neither the press nor the release, whether or not the address is one steg opens. If the pointer moves to another cell first, the program receives the press and what follows, as it would have. A Command-click anywhere else, or before the address is shown, reaches the program as today.

Checked by: window tests of the bytes sent in each case.

### R12: With no mouse reporting, a gesture scrolls or selects, but for the one that opens a link

- replaces: a-terminal-to-use-every-day.R6

The wheel or trackpad scrolls the view. A drag held with the primary button selects text. On the alternate screen with no mouse reporting on, the wheel sends the program plain Up and Down arrow keys. Holding Shift while dragging always selects, even over a pane whose program has mouse reporting on. A left press with Command on a link whose address is shown, released on the same cell, starts no selection. If the pointer moves to another cell first, the selection starts from the cell pressed.

Checked by: the existing tests of scrolling and selection, and window tests of the two Command cases.

### R13: No address travels with the screen

`Screen`, `ScreenUpdate` and `Page` gain no address and no list of links. An address reaches a client only as the answer to `pane.link`.

Checked by: review of the shapes, and the existing round-trip tests of the screen.

## Design

**What is there.** `CellStyle::link` (`crates/sdk/src/screen.rs`) marks OSC 8 cells. `Terminal::link_at` (`crates/kernel/src/terminal.rs`) answers one viewport cell and has only test callers. The vendored engine says whether a row is soft-wrapped (`is_wrapped`, `third_party/ghostty-vt-patched/src/screen.rs`), and `crates/kernel/src/find.rs` already reads it to match across a wrap. The window's press, drag and release handling is in `crates/app/src/window.rs`, and `mouse::decide` (`crates/app/src/mouse.rs`) looks at Shift but not Command. GPUI's `App::open_url` hands a string to `NSWorkspace` with no check of its own, so R6 is steg's to apply.

**Finding a link.** The kernel does it, so every client gets the same answer. A new `crates/kernel/src/link.rs` (new) reads the logical line around the asked cell, within a fixed limit, takes the OSC 8 address if the cell has one and otherwise applies R3, and returns the address with its cells. `link_at` changes to take any kept row, not only the viewport's. Finding a row deep in scrollback cell by cell was slow for whole-buffer reads (see `Terminal::text`), so the plan measures one request at the far end of a full scrollback.

**Shapes.** A new `crates/sdk/src/link.rs` (new) holds the reply and the R6 function, which does no I/O. The method is described in `crates/sdk/src/description/methods/pane.rs`, dispatched in `crates/server/src/dispatch/pane.rs`, `dispatch/lookup.rs`, `runtime/mod.rs`, `runtime/input.rs` and `pane.rs`, the way `pane.find` is. The CLI command comes from the description. A request by row identity while the alternate screen is up answers no link, as `pane.page` refuses then; a request by screen row works there.

**The window.** It asks `pane.link` only while Command is held, on the pane under the pointer: by screen row for the live view and by row identity when scrolled back. It asks again when the cells under the pointer change. An answer for a cell the pointer has left is dropped. A server too old to know the method answers an error, and the window then marks and opens nothing. The decision of what a press does stays a pure function beside `mouse::decide`, with the shown link as one of its inputs. Changes are in `crates/app/src/window.rs`, `mouse.rs`, `terminal_element.rs`, `client.rs` and a new `crates/app/src/link.rs` (new), and in `crates/ui` for what the design draws.

**Wrapped lines (Q6).** This work needs no wrap flag on the wire, because the kernel joins the rows itself. It adds the kernel's way of reading a logical line around a row. `copy-a-wrapped-line-as-one-line` can use that, and its own spec says what it puts on the wire.

**What this changes in accepted documents.**

- doc-9 R116: the cell flag keeps meaning an OSC 8 link only. A plain address is found when asked (C6). "When a person acts on a link" is read to include holding Command over it.
- doc-9 R17 and R14: "clickable links" and "OSC 8 links" are met by this spec for M1.
- doc-2: `pane link` is added to "Verbs one noun owns" (section 3) and to the table in section 8, which doc-2 says is a change to that document.
- `a-terminal-to-use-every-day` R5 and R6 are replaced by R11 and R12.
- No decision record needs to change.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A program that has asked for the mouse still receives the clicks it receives today, except the gesture that opens a link when it is made on a link (Q2). | R11. A Command-click on a shown address that steg refuses to open is also withheld, so that a click on a link never does one thing or the other depending on the address (C5). |
| Selecting and copying text in a pane works as it does today. | R12, and R9 for Shift. The one gesture that no longer selects is a Command-click on a shown link. |
| A link's address is not carried with the screen (R116). | R13. |
| Printing a link opens nothing: only a person's own action does. | R9 and R10. |
| Anything the app can do with a link, the CLI can do through the same API (doc-1, principles 1 and 3). | Not met for opening. R1 and R5 give the CLI everything the app learns about a link, but `steg` has no command that opens one (C3). |

## Open questions from intent

### Q1: How does a link look, at rest and under the pointer, and where is its address shown?
- answer: carried

To C4. The design artifact was read again for this spec (version 1798168242-fe7a, all its pages under `project/`). It says nothing about links in a pane. It has a tooltip for a button that has lost its label (`Atoms.dc.html`, `Layout.dc.html`), and says nothing about using one for a link. The intent's recommendation, to draw this first, was not done before this spec, so R7 and R8 require what is shown and leave how it looks to the design.

### Q2: Which gesture opens a link?
- answer: answered

Command-click, and in a program that has asked for the mouse it opens the link (R9, R11). This takes the intent's recommendation; the owner has not confirmed it.

### Q3: Which kinds of address may be opened?
- answer: carried

To C1, as a matter of security. Meanwhile R6 requires the intent's recommendation, `http`, `https` and `mailto` only, narrowed further by the form of the address.

### Q4: Are plain web addresses part of this?
- answer: answered

Yes (R3, R4). This takes the intent's recommendation; the owner has not confirmed it.

### Q5: Do file paths count as links?
- answer: answered

No (R3, and R6 refuses `file:`). This takes the intent's recommendation; the owner has not confirmed it.

### Q6: Which work adds the fact that a line wrapped?
- answer: answered

Whichever is built first. Here it is a reading of a logical line inside the kernel, which the copy work can use; see "Wrapped lines" under Design. This takes the intent's recommendation; the owner has not confirmed it.

## Areas of concern

### C1: An address a program printed could start something harmful when opened
- owner: Bruk Habtu

Any program, a file it prints or a remote host can put any address behind any text. Opening `file:` or another app's scheme can launch software or make it act. R6 is the safest rule that still opens ordinary web and mail links, and it holds until the owner says otherwise. Its costs: a web address with a non-ASCII character in it, or with a user name before the host, is shown and not opened, and so is any other scheme, such as `vscode:` or `ssh:`. `mailto:` can fill in a message's subject and body; nothing is sent without the person.

### C2: A person may open an address other than the one they think
- owner: Bruk Habtu

The visible text of an OSC 8 link need not match its address, which is why R8 and R9 open only an address already shown. What remains: a host that only looks like another (`rnicrosoft.com`, or one written `xn--`, shown as written); a program that draws its own imitation of the shown address inside the grid; an address replaced a moment before the click, where the window shows the new one too briefly to be read; a program that breaks a long address with its own line breaks, so that only the first part is the link; and, once a pane's server is on another Mac (M3), a `localhost` address that then means the wrong machine. None of these is detected. steg has no list of bad hosts and this spec adds none.

### C3: The CLI cannot open a link, and two constraints pull apart there
- owner: Bruk Habtu

"Anything the app can do with a link, the CLI can do" asks for a way to open one. "Only a person's own action does" opens a link cannot be checked for a command: coding agents run `steg`, and a command that opened a link would let an agent, steered by text on a screen, open an address. Meanwhile `steg` opens nothing (R5, R10); a person runs `open` on the address it prints. Proposed: keep it so, and record that opening is the client's own act and not part of the API. The other choice is a flag on `pane link` that opens under R6.

### C4: The design does not draw links
- owner: Bruk Habtu

R7 and R8 need a look for a linked cell at rest, for the marked link, and for the shown address, including a refused one. No value for these may be invented. Proposed: draw them in the design artifact before the tasks that draw them are cut. The method, the CLI and the rules (R1 to R6, R13) do not wait for this.

### C5: Command-click no longer always reaches a program that uses the mouse
- owner: Bruk Habtu

A program that gives Command-click its own meaning loses it on a link (R11). Today such a click reaches the program as a plain click. It applies only where steg has shown a link's address.

### C6: A cell of a plain address does not say it is a link
- owner: Bruk Habtu

doc-9 R116 says a cell says whether it is part of a link. Doing that for plain addresses means searching the text of every changed row, and its wrapped neighbours, each time the screen is sent, which works against R19's typing budget. Proposed: the flag stays OSC 8 only, and a plain address is marked when Command is held over it (R7, R8). If the owner wants plain addresses marked at rest, that is a further requirement with its own measurement.
