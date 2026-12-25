---
kind: intent
author: Bruk Habtu
---
# Intent: A person can add their own Python program that reacts to steg and adds actions

## Problem

An agent drafted this intent. The author has not stated it in their own words: it rests on requirements already written, quoted below, and merging it is how it becomes theirs.

doc-1 says of steg: "A desktop app and a CLI are clients of that server, and Python extends all three." The requirements for that are doc-12's R41-R47 and R72-R77. doc-1 puts them in release M2, "Extendable".

On `main`, 2026-12-25, that part is not built:

- Steg runs no Python program. Automating a reaction to an event means writing a process around `steg event watch`, and starting and minding it oneself.
- The palette offers only the app's built-in actions.
- The CLI cannot run an action by name. doc-2 lists `plugin list`, `action list` and `action run` among the commands of later releases.

The basis is that the spec requires it. It is not a gap reported from daily use.

## Proposed outcome

- A Python program listed in the config runs beside the server, in a process of its own, and no program that is not listed is run (R41).
- It can declare third-party dependencies, which are resolved with uv into an environment of its own, apart from other plugins' and from any virtual environment active in a pane (R45).
- It can subscribe to any event, keep running to handle it, and do with sessions, tabs and panes whatever the public API offers (R42).
- It can add an action that appears in the palette with the plugin's name beside it, can be bound to a key, and can be run from the CLI (R43).
- `steg plugin list` and `steg action list` show what is running and which actions there are (doc-2).
- When it stops or dies, what it added disappears and nothing else changes (R44).
- When it raises, hangs or crashes, no session ends, typing and built-in keys keep working, and the person can see the error and its traceback (R46).
- A host with no Python installed runs the server, the app and the built-in keys as before (R47).

## Affected users and systems

- One person using steg on a Mac, and the coding agents working in their terminals.
- The server, which runs beside these programs; the CLI; and the app's palette and key bindings.
- The sdk, which is steg's public interface, and whatever a Python program uses to reach it.

Not in this intent: showing files in viewer panes (R63-R71), the Claude Code skill and hook (R53, R54), program status (doc-11), and a notification sent by a plugin. R74 allows one, but the API offers none, and `be-told-when-a-pane-needs-you` covers only steg's own waiting and failed statuses. A plugin can show a status once `see-what-a-program-is-doing` is built.

This depends on there being a Python config that lists the programs to run (R40, R48). That is the subject of a separate intent, `keep-settings-in-a-python-config`, which is not merged yet.

## Constraints

- No Python runs inside the server or the app (R72).
- A key press never waits on Python, and a plugin is not in the path of typing or of terminal output (R73).
- A plugin cannot draw in the app's own interface: what it shows is a terminal pane, a session colour, a label, a status or a notification (R74).
- A plugin reaches nothing the public API does not offer (R75).
- A plugin cannot remove or alter built-in behaviour (R76).
- A plugin cannot read or change another plugin's state, call into its code or invoke its actions (R77). This guards against mistakes; it is not a security sandbox (doc-1, section 8).
- An action from a plugin looks as the Design artifact (decision-10) draws it: its palette row reads "plugin · git-tools" on the right in the Molecules and Organisms pages, and the Icon set page has a "Plugin" icon, "An action that comes from a plugin."

## Open questions

The recommendations are the drafter's, not the author's.

### Q1: Does steg offer a Python client library, and if so is it bindings over the sdk or generated from the API description?

doc-12 leaves open whether steg offers one at all, and doc-16 leaves open which kind, "to be decided when M2 is broken down"; R106 keeps bindings possible. Recommendation: yes, offer one, and the spec decides the kind after comparing what each costs to install and to keep in step with the API.

### Q2: Can a one-off script that is not a plugin use the same library?

No requirement says. Recommendation: yes. R75 already gives a plugin nothing private, so a script run by hand has no reason to be shut out.

The library's reference pages belong to this intent, since `read-reference-docs-for-the-cli-and-api` leaves Python out. Recommendation: they are made and checked the same way as the CLI and API pages, so they match the build.

### Q3: Can `action run` also run the window's built-in actions?

doc-2 says an action is "a named operation, built in or from a plugin", but the built-in actions live in the app, which may not be open. Recommendation: list and run plugin actions first, and have the spec say which built-in ones can be run with no window.

### Q4: Can an action ask for a line of input, or offer a list to choose from?

Rex's actions can (`rex.ui.input` and `rex.ui.pick`, on its Custom UI page). The design's palette already has a follow-up step for "answering what an action asks" (`project/Organisms.dc.html`, Command palette), drawn by steg and shown there for a built-in action. Whether a plugin's action may use it is not said, and R74 forbids only the plugin drawing. Recommendation: leave it out of the first cut by choice, not because R74 forbids it, and raise it again if a real plugin needs it.

### Q5: How does a person see a plugin's error and traceback?

R46 requires that they do. No mention of a plugin failing was found in the Design artifact, searched on 2026-12-25. Recommendation: from the CLI to begin with; anything shown in the window needs a design first.

### Q6: Is running a program and adding actions one piece of work, or two?

Recommendation: the spec may split them, with running, events and limits (R41, R42, R44-R47) first and actions and keys (R43) after.

### Q7: Which program will the author judge it with?

None has been named. Recommendation: the author names one they would use daily before the spec is accepted. The "git-tools" in the design is taken to be an example only.
