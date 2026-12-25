---
kind: spec
---
# Spec: A person can stop programs in panes from copying to the Mac clipboard

**Not confirmed by the owner.** An agent wrote this spec. The intent's questions are settled or carried on the drafter's recommendations, which Bruk has not confirmed. C1 to C4 are about security or what is on the clipboard, and are his to decide.

"A program's copy", "the window" and "the clipboard" mean what they do in the spec for `a-program-copies-to-clipboard`, which must be built first. "The setting" is the server setting this spec adds.

## Requirements

### R1: A server setting, `program-clipboard`, says whether programs may copy, and it is `on` until someone changes it

- replaces: a-program-copies-to-clipboard.R6

Its values are `on` and `off`. `steg setting list` and `steg setting show program-clipboard` show it, with no config file and nothing to set up.

### R2: `steg setting set` and `steg setting unset` turn copying off and on again

`setting set program-clipboard --value off` turns it off and `--value on` turns it on.
`setting unset program-clipboard` returns it to the config file's value, or `on` when the file
names none; the file is that of `keep-settings-in-a-python-config`, whose R3 and R6 say how it
applies. Any other value is refused and changes nothing. A program in a pane can use the same
commands (C3).

### R3: While the setting is off, nothing a program prints changes the clipboard

This holds for every pane and every sequence that would otherwise copy. The clipboard keeps what it had. No client is sent the text, and it is not kept: turning copying on later delivers nothing that was printed while it was off. The program is told nothing, and the window shows nothing. Turning it off does not remove text already copied.

### R4: A change applies at once to panes already running and windows already open

No program, window or server is restarted. After the server has answered a change to `off`, it starts sending no copy to any client, one that was waiting to be sent included.

### R5: Nothing a program prints changes the setting

No escape sequence turns copying on or off.

### R6: "Settings: Copy from programs…" in the palette shows the setting and changes it

It is listed with the other settings, after "Settings: Theme…", with "on" or "off" at the far end, and is there with no session open too. Choosing it opens a second step, as the theme's does:

- the input shows "Settings: Copy from programs" as a chip;
- the rows are "On" and "Off", with "current" at the far end of the one in force;
- when what is typed matches neither, it says `No choice matches "x"`, then "There are two: on and off.";
- the footer, Backspace, Escape, the wait for the server's answer and the words for a refusal are those of the theme's step.

A change made elsewhere, such as from the CLI, shows in an open window's palette.

### R7: The palette never says "off" unless the server has said so

With a server that does not know the setting, the row shows no value, and choosing a value shows the server's refusal.

### R8: There is one setting for every session and pane, and a chosen value lasts for this run of the server

A server that has just started has the config file's value, or `on` when the file names none
(C1, C2).

### R9: Selecting with the mouse, Cmd-C and Cmd-V behave the same whether the setting is on or off

## Design

Read in the code on `main` at cac30b60.

### What is there

- The settings are a closed list in `crates/sdk/src/setting.rs`, with one entry, `appearance`. `intent/the-cursor-animates-by-default` adds another, not there yet.
- The kernel's store (`crates/kernel/src/setting.rs`) and the server's `setting.list`, `show`, `set` and `unset` (`crates/server/src/dispatch/setting.rs`) work from that list, and so does the CLI. A new entry needs no code in them.
- The server holds the values in memory (`crates/server/src/runtime/mod.rs`) and sends `setting.changed` to every subscriber after a `set` or `unset` (`emit_setting_changed_event`, `crates/server/src/runtime/events.rs`).
- The app reads `appearance` at startup (`crates/app/src/startup.rs`), then follows `setting.changed` (`crates/app/src/theme_setting.rs`, `window.rs`). The palette has one setting row and its second step (`crates/app/src/actions.rs`, `palette.rs`).
- A program's copy is not built: the kernel drops it (`drain_events`, `crates/kernel/src/terminal.rs`).

### Server side

- `crates/sdk/src/setting.rs` gains `program-clipboard`: a choice of `on` and `off`, default `on`. A choice, not a boolean, to match the cursor setting that is coming.
- The server alone enforces it, so no client has to. Where `apply_event_locked` would give a copy to the clients viewing the session (the clipboard spec, "The server"), it first reads the setting, and drops the text when it is `off` (R3).
- When a `set` leaves it `off`, the server empties each client's waiting copy (`crates/server/src/outbound.rs`), under the same lock as the change and before it replies (R4). A copy already being written to a socket arrives.
- No escape sequence reaches the setting store today, and none is added (R5).
- The kernel, the protocol and the CLI do not change.

### The app

- `crates/app/src/clipboard_setting.rs` (new) holds the values and their words, as `theme_setting.rs` does. `startup.rs` reads the setting, `window.rs` follows it and sends the choice, `actions.rs` and `palette.rs` gain the row and the step (R6). A refused read leaves the value unknown, not `on` or `off` (R7).
- The app does not filter `pane.copied` itself, and Cmd-C and Cmd-V are not touched (R9).

### The design

The Design artifact (decision-10; read at version 1798168242-fe7a) says in `project/States.dc.html`, "Settings": "Each row shows its current value on the right. Return opens a follow-up step with the choices", and a change "Applies at once and lasts for this run of the server". Its card draws four rows, none for this setting. `project/App.dc.html`, `app.pal.step === 'theme'`, draws the second step R6 follows. The words for this setting are this spec's. The ten pages searched, `IconSet` and `CursorMotion` not among them, say nothing about the clipboard. No new visual value is needed.

### How it is proved

- A unit test of the new entry: R1.
- Server tests over a real socket with a client viewing the session: off, on and `unset`; a copy waiting when it is turned off; a copy made while off and then turned on: R2, R3, R4, R5, R8.
- App tests of the row, the step, a change from outside, and a refused read: R6, R7.
- A capture scenario that turns it off in the palette, has a program copy, and pastes to show the earlier text, with stills of the row and the step in light and dark: R3, R6, R9.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Every change a person can make in the app has an equivalent in the API (doc-1). | R2: the palette sends `setting.set`, which the CLI and any client can send. |
| Steg works with no configuration (doc-1). | R1: copying is on with nothing set. |
| There is no settings window, and steg never writes to the config file (doc-10 R80, decision-9). | R6 and R8: a palette action and an override the server holds in memory. No file is written and no decision record changes. |
| This depends on `a-program-copies-to-clipboard` being built. It ends that spec's R6 and says so, and leaves its other requirements in force. | R1 replaces R6 and no other. No task of this intent starts before that one is built. C5 says how the others read while copying is off. |
| Selecting with the mouse, Cmd-C and Cmd-V keep working as they do now. | R9. |

## Open questions from intent

### Q1: Is it acceptable that "off" returns to "on" when the server stops?
- answer: carried

About security, so carried to C1. Meanwhile the intent's recommendation applies, which Bruk has not confirmed: keep to decision-9 (R8).

### Q2: Is there one switch for everything, or also one for each session or pane?
- answer: answered

One for everything (R8). The intent's recommendation, not confirmed by Bruk.

### Q3: Is the person shown that a copy was refused?
- answer: carried

It bears on what a person then pastes, so carried to C4. Meanwhile the intent's recommendation applies, not confirmed by Bruk: nothing is shown (R3).

### Q4: What does the row in the palette say?
- answer: answered

"Settings: Copy from programs…", with "on" or "off" (R6). The form is the intent's recommendation; the words are this spec's. Neither is confirmed by Bruk.

### Q5: Should copying be on until someone turns it off?
- answer: carried

About security, so carried to C2. Meanwhile it is on (R1), as the intent's proposed outcome and recommendation say, not confirmed by Bruk.

## Areas of concern

### C1: A person who turned copying off can have it on again without knowing
- owner: Bruk

The value goes when the server stops: a reboot, a crash, a stop, or "Start again" in the window. A server started on demand also stops by itself after 30 seconds with no sessions and no clients (doc-8 R99), so ending the last session and quitting the app is enough. Nothing says the value has gone back.

Safer would be for `off` to outlast the server. That conflicts with decision-9, by which a setting lasts for one run until the config file exists, so this spec does not require it. Meanwhile the value in force can always be read (R1, R6). Choices: accept it; hold `off` in the config file once `keep-settings-in-a-python-config` is built, which changes no decision; or change decision-9 by its own pull request and then this spec.

### C2: Until someone turns it off, any printed bytes can still replace the clipboard
- owner: Bruk

This is C2 of the clipboard spec. A switch helps only a person who knows to use it. Off by default would be safer, but the intent says copying is on unless someone turns it off, and doc-9 R14 asks for OSC 52. If off is wanted, R1's default and the intent's outcome change.

### C3: A program running in a pane can turn copying back on, and nothing says so
- owner: Bruk

The intent lets a program use `setting set`, and the server cannot tell which program asked. The switch therefore protects against bytes that are only printed, such as a file shown with `cat` or output from another machine over ssh. It does not protect against a hostile program running on the Mac, which can also change the clipboard without steg. Proposed: accept this.

### C4: A refused copy is silent, so a person may paste something older
- owner: Bruk

A program such as tmux can report that it copied when the clipboard still holds earlier text, which could be a password, and the person pastes it where it was not meant to go. Showing a refusal needs a design that does not exist. Proposed: show nothing for now, as for a copy that succeeds (the clipboard spec, R5).

### C5: Other requirements say a program's copy arrives, with no exception for this setting
- owner: Bruk

R1, R3, R8 and R10 of the clipboard spec, and the "OSC 52 clipboard" of doc-9 R14, cannot hold while copying is off. The intent keeps the clipboard spec's other requirements in force, and a requirement can end only one other. Proposed: read them as holding while the setting is on, which is the default, and rewrite none.
