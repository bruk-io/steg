---
kind: intent
author: Bruk Habtu
---
# Intent: A person or agent can show a file in a pane beside the current one

An agent drafted this intent. Bruk asked for the missing intents to be captured; he has not
worded this one. It rests on requirements already in the specs (doc-12 R63, R64, R67, R68
and R71, all M2) and on what decision-4 already answered (A5 and B1). Its open questions and
the recommendations under them are the agent's.

## Problem

doc-12 says what is wanted: "Claude Desktop shows documents and previews in a side panel and
decides what to show and when. Steg gives an agent, or a person, the same ability from the CLI."

Steg does not give it yet. To show a document, an agent or a person has to split a pane and
choose and start a viewer program themselves. Nothing chooses a viewer by the file's type,
reuses a pane that already shows the file, or shows content that is piped in and saved nowhere.

## Proposed outcome

- One CLI command shows a file in a new pane beside the pane the command ran in, in a read-only viewer that steg chooses. It can be put in a new tab instead. (R63)
- Keyboard focus stays where it was unless focus is asked for, "so an agent showing something
  does not interrupt typing". (R64)
- Showing a file that is already shown in the same tab reuses that pane. (R67)
- From the CLI, a viewer's content can be replaced with another file, and its pane closed. (R67)
- Content can be given on standard input in place of a file, with its type named. (R68)
- Nothing shown this way can be edited from the viewer. (R71)

Not in this intent: viewers that steg packages itself (R65), a viewer that follows its file as it
changes (R66), setting which viewer handles which file type in the config (R69), which follows
once the Python config exists (`keep-settings-in-a-python-config`, pull request 406) and needs an
owner, and editing in a viewer. Teaching the Claude Code skill to open a viewer (R70) belongs to
whichever of this intent and `let-an-agent-drive-steg-unaided`, which makes the skill, is built
second.

## Affected users and systems

- A person at a steg window, and the coding agents working in their terminals.
- The `steg` command, the sdk's API description, and the kernel and server that open the pane.
- The Python config, which is where R40 and R69 put the choice of viewer. It is not built,
  and this intent does not build it.

## Constraints

- A viewer is a terminal program in an ordinary pane; the app draws no new kind of pane (doc-12).
- No new verb or noun is added to the CLI (doc-2 section 8, decision-4 A5).
- What the command does is available through the API, and the pane it opens shows in the window
  (doc-1 section 3).
- Steg works with no configuration (doc-1 section 3).
- No Python runs inside the server or the app (R72).
- The spec documents and decision records keep their requirement numbers and are not rewritten by
  this intent.

## Open questions

### Q1: How does this arrive when there is no config yet?

R69 puts the choice of viewer in the Python config (R40), which is not built. That config is the
subject of `keep-settings-in-a-python-config`, proposed separately, which leaves what viewers
listed in the file then do (R69) to other work. The recommendation is to build this without
waiting for the config, with a built-in choice that the config can later override. That order
delivers R63 only in part, since R65 says that until steg packages viewers R63 runs the program
the config maps to the file's type. The alternative is to wait for the config and include R69 in
this intent.

### Q2: Which program is the default viewer?

Steg packages none (R65), and it has to work with no configuration. The recommendation is `less`,
which comes with macOS, for every text type, set up so that it cannot start an editor or a shell
(R71). Markdown and diffs would then show as plain text until the config names something better.

### Q3: What should happen to a file that is not text, or whose type is not recognised?

No requirement says. The recommendation is to refuse a file that is not text, with a message
saying so, and to show any unrecognised text type in the default viewer.

### Q4: Does piped content reuse a pane?

R67 reuses a pane for the same file, and piped content has no file. The recommendation is a new
pane each time, with the content of a named pane replaced when the command asks for that.

### Q5: Does the window need its own way to show a file?

doc-1 says every UI action has an API equivalent, not the reverse, and these requirements name
only the CLI. The recommendation is the CLI alone for now.
