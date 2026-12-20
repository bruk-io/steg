---
kind: intent
author: Bruk Habtu
---
# Intent: A command line a person can read

## Problem

On 2026-12-20, Bruk, the owner, was using `steg` from a terminal that is not a steg pane, against the app built from main.

He ran `steg pane list 00000002` and got: "steg: target `00000002` has no session, and this connection has no session context to fall back on". He ran `steg pane list` and `steg pane show`, each with no target, and got "steg: no target given, and this connection has no tab context to fall back on" and "steg: no target given, and this connection has no pane context to fall back on". He then ran `steg pane` alone and `steg` alone; each printed only a bare list of words - the verbs, the nouns - with no description. His words: "steg pane list works inside steg but not outside of steg".

He also ran `steg session list`, `steg pane list 1/1` and `steg pane show 1/1/1`, and pasted the output: single lines of tab-separated values with no header, empty columns as runs of blank space, and a pane's size printed as JSON (`{"columns":115,"rows":30}`); `pane show` printed the same single line as `pane list`. His words: "Also check these outputs - they are hard to read. How does kubectl show table data like this? or how does docker show it".

As context on the output question, not as a design he asked for: `kubectl get` prints an aligned table with an upper-case header row by default, also when piped, with `--no-headers`, `-o wide`, `-o json|yaml|name|jsonpath|custom-columns`, shows an empty cell as `<none>`, and `kubectl describe` prints one object as labelled lines; `docker ps` prints an aligned table with a header, `-q` for ids only, `--format` for a template or JSON, `--no-trunc`, and `docker inspect` prints one object as JSON.

The orchestrator put the output question to him directly: "I lean towards the same output everywhere plus --json for scripts", and he replied on 2026-12-20: "agreed and we can reverse that earlier decision." This settles that the readable form is not limited to an interactive terminal: it is the same whether or not stdout is a terminal, and `--json` is the form a script uses instead, as recorded under Proposed outcome and Constraints below.

Checking the code and the product spec turned up context for these problems, recorded here, not as the problem itself and not as a solution:

- Inside a steg terminal, the server sets `STEG_SESSION`, `STEG_TAB` and `STEG_PANE` in the pane's own program's environment (`crates/server/src/env.rs` lines 53-58), and the CLI reads them off its own process environment when it connects (`crates/steg/src/cli/connect.rs` lines 138-140). A `steg` run from a terminal that is not a steg pane has none of these set, so there is no context to fall back on; doc-2 says this plainly: "Outside a steg terminal there is no context, so a command that needs a target and is given none fails with status 2 and says so" (`docs/spec/doc-2 - Spec-CLI.md`, section 4, "Context").
- The two messages Bruk hit are both produced in `crates/server/src/dispatch/lookup.rs`: `missing_context` (lines 70-74) for no target at all ("no target given, and this connection has no {kind} context to fall back on"), and `incomplete_target` (lines 86-90) for a target that was given but is too short for the missing part ("target `{part}` has no {kind}, and this connection has no {kind} context to fall back on"). Neither message says what a person could type instead.
- `steg` alone and `steg <noun>` alone are produced in `crates/steg/src/main.rs`: lines 46-52 print each noun with `println!("{noun}")` and nothing else when no subcommand is given at all, and lines 69-75 do the same for a noun's verbs. Doc-2 section 2 already decided that both should list rather than fail ("`steg <noun>` alone lists that noun's verbs, and `steg` alone lists the nouns; both succeed, with status 0"); it says nothing about a description accompanying each line, and the code prints none.
- Doc-2's written decision on output today is stated three times: section 6 itself ("A list is one record per line, tab-separated, in a fixed column order, with full identifiers. No header line and no alignment, ever: its bytes are the same piped or not. This is the one place steg deliberately does not follow Rex, which prints a table meant for reading with short identifiers."); section 9's summary of the same decision, dated 2026-11-15 ("Lists are tab-separated, with full identifiers, no header and no alignment, the same piped or not (section 6). Not as Rex."); and section 10's comparison table row against Rex ("Tab-separated, full identifiers, no header | The same bytes piped or not"). The decision record `docs/decisions/decision-4 - The-CLI-keeps-stegs-grammar-and-follows-Rex-where-undecided.md` also records it, as points A2 and B10 (line 68: "A2 and B10 | Not as Rex: a list is tab-separated, with full identifiers, no header and no alignment, the same piped or not"; its own "Recommended" text for each, lines 94-108 and 335-344). The renderer that follows all of this, `crates/steg/src/cli/output.rs`, produces exactly what Bruk pasted: a tab-separated row per record with no header (`render_records`, `record_row`), and a field such as a pane's size rendered as its own compact JSON rather than a readable form, because the renderer matches the real JSON value rather than a per-field display rule (`scalar_text`, lines 266-285, whose own comment names `pane_fields`'s `size` as one of the fields this affects).
- Doc-1's requirement R34 (M1) is already in force: "Output is readable by a person by default and available as JSON." What a person gets by default today - a bare tab-separated line, a size as JSON - is itself what this intent questions against that requirement, not only against doc-2's own stricter decision.

## Proposed outcome

The following four are the orchestrator's recommendations, not yet answered by Bruk, who has delegated such decisions to the orchestrator standing in for him on merges and other decisions:

- From outside a pane, a command given no target works out a default: if there is exactly one candidate (one session; one tab in it; one pane in it) it is used; otherwise the command uses what the app's window is showing (its session, that session's current tab, that tab's current pane); only if neither applies does it refuse, and then it lists the choices and what to type. Inside a pane, nothing changes.
- An error about a target says what a person can type next, with a concrete example built from what exists.
- `steg` alone and `steg <noun>` alone print each noun or verb with a one-line description.
- Lists printed for a person are readable: a header row, aligned columns, an empty value shown as a visible placeholder, a size shown as `115x30`, not JSON. `show` prints one thing as labelled lines, one field per line.

The following is Bruk's own decision, from his reply quoted under Problem above, and is settled, not a recommendation:

- The readable table, with its header, is printed the same whether or not stdout is a terminal - not only when a person is watching. `--json` is the form a script uses instead. `-q` is unchanged.

## Affected users and systems

- Bruk, using the `steg` CLI from a terminal that is not a steg pane, and from inside one.
- Target resolution for a command given no target, or a target too short for the missing part to come from context (doc-2 section 4; `crates/server/src/dispatch/lookup.rs`).
- The context a pane's own environment carries (`STEG_SESSION`/`STEG_TAB`/`STEG_PANE`; `crates/server/src/env.rs`; `crates/steg/src/cli/connect.rs`).
- `steg` alone and `steg <noun>` alone, and their listing (`crates/steg/src/main.rs`).
- How a list and a single record print for a person, and the written decision on it (doc-2 sections 6 and 9; `crates/steg/src/cli/output.rs`).
- `--json` and `-q`, which this intent leaves as they are.
- The other accepted intent `names-for-panes-nobody-named`, which overlaps with this one on error wording and on a name column, and on how a target is typed.

## Constraints

- `--json` output does not change.
- `-q` output does not change.
- Exit statuses do not change.
- The wire protocol does not change.
- Doc-2's written decision on output ("No header line and no alignment, ever... its bytes are the same piped or not", stated in sections 6, 9 and 10, decided by Bruk on 2026-11-15) is reversed on Bruk's own word, quoted under Problem above, not silently contradicted: the spec that follows this intent rewords all three passages in doc-2, and `docs/decisions/decision-4 - The-CLI-keeps-stegs-grammar-and-follows-Rex-where-undecided.md`, whose points A2 and B10 record the same decision, is changed to match by a pull request containing nothing else, as the repository's rule for a decision record requires.

## Open questions

### Q1: Is a `--no-headers` flag or an output-format flag added, and how does it sit with the CLI design rules (noun-verb grammar, universal flags, data-only stdout)?

kubectl and docker both offer a flag to drop the header or choose a format; nothing here says steg must.

### Q2: What are the columns, and their order, for each list, and which columns does a narrow terminal drop?

### Q3: How does this intent's work meet the other accepted intent `names-for-panes-nobody-named`?

That intent adds a pane `name`, changes how targets are typed (`session:tab.pane`), and has a task for help and errors that say what a target can be. The two overlap on error wording and on the name column and must be ordered; this intent does not design that ordering.

### Q4: What does "the app's window is showing" mean when several app windows or clients are connected, or when none is?
