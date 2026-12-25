---
kind: intent
author: Bruk Habtu
---
# Intent: A person can choose how much history a pane keeps, and clear it

## Problem

An agent drafted this intent. Nobody has described the problem in their own words: it rests on the requirements and on the code on `main`, read 2026-12-25. Merging it is what would make it wanted.

Setting the limit is a requirement. doc-9 R15 (M1): "The server keeps scrollback per pane up to a configurable limit, 10,000 lines by default." doc-10 R80 (M1): "A setting is changed from the palette, applies at once, and is an override the server remembers."

Clearing a pane's history is not a requirement, and nobody has asked for it. The basis for that part is the drafter's expectation of daily use.

- Every pane keeps 10,000 lines (`DEFAULT_SCROLLBACK_LINES` in `crates/server/src/pane.rs`), which a long agent run or build can pass. Nothing changes the number. The settings registry (`crates/sdk/src/setting.rs`) holds one setting, `appearance`.
- Neither the window nor the CLI has a way to clear a pane's history.

## Proposed outcome

- A person can set how many lines of history a pane keeps, from the palette and from the CLI, and the same is possible through the API.
- With nothing set, a pane keeps 10,000 lines.
- After changing the limit, a person can tell whether panes already running follow it.
- Before or when a person lowers the limit, they are told what history is lost.
- A person can clear a pane's screen and history from the window.
- The same clearing can be done through the API and from the CLI.

Not in this intent: keeping history after the server stops, and font settings (R23).

## Affected users and systems

- A person using steg as their terminal on one Mac, and the coding agents and builds running in its panes.
- Clients that read a pane's history, through the CLI or the API.
- The sdk, the kernel, the server, the `steg` CLI and the app.
- Release M1.

## Constraints

- steg works with no configuration (doc-1, R22).
- Anything the window can do here, the CLI and the API can do too (doc-1).
- There is no settings window, and steg never writes to the config file (R80, decision-9).
- Every key the app takes for itself holds Cmd, so none is taken from a program (`a-window-to-work-in` Q2).
- Finding, selecting and capturing text in history keep working within whatever is kept.
- The Design artifact (decision-10) says nothing about a scrollback limit or clearing a pane: all twelve of its pages were searched on 2026-12-25. Nothing new is drawn without a design for it.

## Open questions

The recommendations are the drafter's, not the owner's.

### Q1: One limit for all panes, or also one for a single pane?

R15 says the limit is "per pane", which can mean that each pane has its own allowance or that each can be set. Recommendation: one setting that applies to every pane, each with that allowance.

### Q2: Do panes already running follow a new limit?

R80 says a setting "applies at once". Recommendation: yes. A higher limit keeps more from then on and brings nothing back, and a lower one drops the oldest lines at once.

### Q3: What is the highest limit allowed?

Steg bounds history by lines only (`crates/kernel/src/terminal.rs` turns the engine's byte limit off), so memory grows with the limit, the width of the lines and the number of panes. Recommendation: refuse values above a fixed maximum, which the spec chooses from a measurement of memory per line. No figure is proposed here.

### Q4: Is the person asked before a lower limit drops history?

Recommendation: no question; the setting says what will be lost where it is chosen, and the CLI says so in its help. A CLI command never prompts.

### Q5: Should clearing be in this intent, given that it cannot be undone?

It could be its own intent, or be dropped. Recommendation: keep it here, as it concerns the same history, and let the owner strike it if it is not wanted.

### Q6: Is Cmd-K wanted for clearing?

Recommendation: yes, with a palette action too. Cmd-K is what many Mac terminals use, and the app binds nothing to it today. The cost is that history can be lost by one mistaken key press.

### Q7: How long does a chosen limit last?

decision-9 says a change "lasts for this run of the server", and also that before the config exists every setting is "an override the server remembers". The kernel holds overrides in memory (`crates/kernel/src/setting.rs`), and doc-2 says one lasts until the server stops. Recommendation: the same here; keeping settings across a server restart is not part of this intent.
