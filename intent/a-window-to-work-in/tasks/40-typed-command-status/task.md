---
kind: task
step: 21
delivers: [R24, R25]
depends: [39-capture-a-real-zsh]
size: 5
---
# Task: In a stock zsh, a command a person types shows as running, then finished or failed

## What to build

One thing a person can do: type a command in a zsh they have not set up for steg, and see it running, then finished or failed, in the pane's caption and in the tab's ring when that tab is not the selected one. Their own zsh configuration loads unchanged.

Plan Step 21, all of it: read it first. It has the design, the reasons and each test. In short:

- `crates/server/src/zsh.rs` (new) decides whether a shell pane gets steg's part and puts the file in place. `launch_spec` (`crates/server/src/runtime/start.rs`) adds the variables it returns, for `Program::Shell` only.
- `crates/server/src/zsh/zshenv` (new) puts `ZDOTDIR` back, adds the two hooks, and sources the person's `.zshenv` last, at top level.
- The kernel, sdk and app already do the rest.

**Added when the plan was approved:** look at steg's folder and at the `.zshenv` in it with `symlink_metadata`, before either is trusted. `paths::directory_is_safe` follows links, so it is not enough for steg's own folder. The folder must be a real directory, owned by this user, with no write for others. The `.zshenv` must be a regular file, not a link, even when the text behind a link is right. If either is anything else, start the shell without steg's part.

**The one thing not to get wrong:** if `ZDOTDIR` points at a folder without that file, zsh skips the person's whole configuration and says nothing. Whenever in doubt, leave `ZDOTDIR` alone.

Do not copy from, install or load the zsh integration in the vendored ghostty source: it is GPLv3.

It is a 5 because it has several moving parts, a real shell and other people's configuration among them. It is not split: marks without the configuration tests are not safe to merge.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.
- Never paste environment output or raw failing output into a commit, pull request or comment. No picture or test may read the person's own zsh files.

## Done when

- `crates/server/tests/zsh.rs` holds the tests the plan's Step 21 lists, on a real server and a real `/bin/zsh`: the status events, with and without `ksharrays` and `nounset`; Ctrl-Z never failed, then `fg` to finished; the configuration comparison with no `ZDOTDIR`, an inherited one, and one set by `.zshenv`; `zsh -l` reading all four files in order; a folder that cannot be made; the file deleted between two panes.
- Unit tests in `zsh.rs` cover each reason to add nothing, including an `/etc/zshenv` that sets `ZDOTDIR` conditionally, steg's folder being a link, and its `.zshenv` being a link.
- The pull request shows the comparison test failing when the line that puts `ZDOTDIR` back is removed.
- Stills from `typed-command-status.toml`: the caption running, finished and failed after typed commands, with a prompt and an alias from the scenario's `.zshrc` in view, and an unselected tab's ring.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try, including how to see that their own configuration loaded.
