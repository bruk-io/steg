---
kind: intent
author: Bruk Habtu
---
# Intent: Names for panes nobody named, and matching part of an id

## Problem

Reaching a pane from the command line today means typing eight-digit ids for the session, tab and pane (`steg pane close 00000001/00000007/00000008`). Panes nobody labelled have nothing shorter a person can say or remember.

On 2026-12-20, Bruk first asked for a shorter way to type an id: "the other thing is that we shouldnt require the 0s all the time, the user should be able to use a shorthand of steg pane close 1/7/8". On learning that steg's ids are hexadecimal, not decimal, he said: "ok so ignore the shortform if its hex."

He then asked for something broader: "I think we also need to be able to generate some sort of human label for unnamed panes. Think about how docker and docker compose work for container naming when none are given. Also when you are trying to stop a container, you often dont need the entire id - i think it will assume the pattern of the id is what you are trying to match on when given like 3 chars. not sure if i am making sense". He also asked, of the id scheme itself: "is there a reason we went with hex vs a uuid?"

He also finds the target's written form hard to read: "i find the / format hard to read.. can we use a scheme path? something with steg://". A target written as `session/tab/pane` is hard for him to read, and he asks whether a URL-like form beginning `steg://` could be used instead.

On 2026-12-20, after reading the options, he answered in two messages, one after the other: "I think generated names and tmux style makes sense" and then "actually im between tmux and steg://". Together these settle that he wants generated names; what they leave open is how a target is written, where he is undecided between tmux's style (`session:tab.pane`) and a `steg://` form. The self-describing-parts idea (`s1/t2/p3`) was the orchestrator's suggestion, not his, and he did not pick it.

The orchestrator then put that suggestion to him directly: tmux style is what a person types; a `steg://` form is the same target printed in links and logs, with room for a host, for example `steg://1:2.1`. He answered, on 2026-12-20: "ok i agree with your suggestion. lets make that change - consider how that id change impacts the different packages like the ui, sdk, server, cli and so on". This settles that he wants generated names; that a target is typed tmux-style (`session:tab.pane`); and that the same target is written with a `steg://` scheme where it is printed for links and logs. The suggestion was the orchestrator's, and he agreed to it.

Checking the product spec and the code turned up context for these questions, recorded here, not as the problem itself and not as a solution:

- The product spec already defines a short way to type a target. `docs/spec/doc-2 - Spec-CLI.md` section 4, and doc-15 R10: each part of a target is a full identifier, a label, a position (1, 2, ...), or the last four or more characters of an identifier, tried in that order. Checked on a running server: positions work today (`steg pane show 1/1/1` resolves session 1, tab 1, pane 1). So part of what Bruk asked for already exists; he did not know it did.
- The last-four-characters form is shadowed by positions when those characters are all digits. Checked on a running server: `steg pane show 0001/0002/0003` was read as positions 1, 2 and 3, not as id suffixes, so tab `0002` resolved to the tab at position 2 (whose actual id was `00000007`), and the pane lookup then failed with "matches nothing among 1 candidate(s)". Because ids are sequential and printed in hex, nearly every id's last four characters are digits, so the suffix form, as specified, almost never means what was typed.
- `crates/sdk/src/ids.rs` documents an id as a counter, printed as hexadecimal at least eight digits wide, padded with leading zeros, "long enough, in the common case, that an identifier's last four characters are still a meaningful match". No decision record or spec passage gives a reason for sequential hex ids over random ids or UUIDs.
- A pane's position is not a stable name: doc-15 R112 says splitting, closing, swapping or moving a pane changes a tab's pane order, so a position found one moment can point at a different pane the next. This is part of why a generated name, unlike a position, is still wanted.
- Docker's container naming, which Bruk pointed to, is context only, not the design: an unnamed container gets a random two-word name (an adjective and a surname, such as `quirky_hopper`); Docker Compose names a container from its project, its service and a number; and Docker accepts any prefix of a container's id that is unique among running containers.

## Proposed outcome

- Every pane that nobody named has a generated name a person can read and type, shown wherever its id is shown, and usable as a target. Whether this also applies to sessions and tabs is open (Q6): Bruk's own words named only panes.
- A person can discover, from the CLI's help or from an error message, that a position and a label are already a shorter way to type a target than the full id.
- Typing part of an identifier, as R10's suffix rule intends, reliably picks out exactly one thing when it should, rather than being silently read as a position; when a target matches more than one thing it is refused, naming the candidates.
- The full id and a label a person chose keep working exactly as they do today.
- A target can be typed tmux-style, as `session:tab.pane`.
- A target can be written and accepted as `steg://...`, carrying the same session, tab and pane parts, for use in links and logs.
- The change is worked through every part of steg that reads, prints, stores or passes a target or an id - the window (app), the SDK, the server, the kernel, the command line, the wire protocol, the environment variables set inside a pane, the docs and the tests - with nothing left on the old form by accident.

## Affected users and systems

- Bruk, using the `steg` CLI from the command line.
- The CLI's target resolution, shared by every command that takes a target (`docs/spec/doc-2 - Spec-CLI.md` section 4).
- Sessions, tabs and panes (doc-15 R10), and how each is labelled, shown and addressed.
- `crates/sdk/src/ids.rs`, if the id scheme itself changes.

## Constraints

- Existing targets keep working: a full id and a label a person chose, exactly as `docs/spec/doc-2 - Spec-CLI.md` section 4 and doc-15 R10 describe them today.

## Open questions

### Q1: Does R10's suffix rule need a different order, a different id shape, or should the suffix form be dropped?

The suffix form is shadowed by positions whenever the suffix is all digits (see Problem), which is nearly always, since ids are sequential hex. Fixing this might mean trying the suffix before the position, changing what an id looks like, or giving up on matching by suffix.

### Q2: Should steg's ids stay sequential and hexadecimal, or move to something else, such as random ids or UUIDs?

Bruk asked why hex was chosen over a UUID; nothing in a decision record or a spec document answers it.

### Q3: Does "typing part of an id" mean a suffix (as R10 already has it), a prefix (as Docker does it), any substring, or something else, once ids no longer collide with positions?

Steg's ids are sequential and zero-padded, so every id sharing a counter shares the same leading characters; a prefix match, as Docker does it, would rarely pick out exactly one thing the way it does for Docker's effectively random ids.

### Q4: Is a generated name stored as the thing's label, or kept apart from it, and does it survive a server restart?

### Q5: Is a generated name unique across the whole server, or only within its session or its tab?

### Q6: Does this apply to sessions and tabs, as well as panes? Bruk's own words named only panes.

### Q7: What happens when a person's own label equals a generated name, or looks like an id or a position?

### Q8: What do `--quiet` and `--json` print now that a target can be typed tmux-style and written as `steg://`?

Both print bare ids today. Does a script get a stable, fixed-shape form it can depend on?

### Q9: Does the `session/tab/pane` path form stay accepted alongside the new tmux-style and `steg://` forms, for how long, or is it removed?

Scripts and the CLI's own tests use the `/` form today.

### Q10: What is the exact shape of a `steg://` target?

Where does a host go, and is the part after the scheme `1:2.1` (tmux-style), or something path-like? M3 is remote and shared (doc-1 section 6), so this needs to leave room for a host.

### Q11: How is a partial target written tmux-style - a pane alone, a tab alone, `:2`, `.1`?

### Q12: May a label contain `:` or `.`, now that those characters mark the tmux-style parts, and what happens to an existing label that does?

### Q13: Do the environment variables steg sets inside a pane keep carrying bare ids, or do they change too?

### Q14: Does the existing grammar (doc-2 section 4) stay as an accepted form for scripts that already depend on it, or does it get migrated deliberately?
