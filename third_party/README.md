# Vendored source

Three separate things live here. The first two are for two separate network surfaces
`ghostty-vt-sys`'s build otherwise reaches at build time (doc-16 open question; R92;
decision-3) - both needed for AC #1: the workspace has to build with the network
unavailable. The third, `ghostty-vt-patched/` (TASK-1.79), is a different kind of
entry: not a network surface closed, but three small patches to the safe `ghostty-vt` crate
itself, carried here until upstream has the same things.

Committed size, measured with `du -sh` on this tree (not the "~54 MB" an earlier draft of this
file and the task's own notes stated - that number double-counted a stray copy, see `ghostty/`
below): `ghostty/` is 23 MB, `ghostty-vt-zig-deps/` is 7.1 MB, `ghostty-vt-patched/` is 500 KB,
about 30.5 MB added to the repository in total.

`ghostty/` also carries two patches to the engine itself, `ghostty-wrap-marks.patch` and
`ghostty-prompt-marks.patch` (below).

## `ghostty/`

Ghostty's own source, exactly as `ghostty-vt-sys` 0.8.0 downloads and verifies it, extracted
here instead so `cargo build` never has to fetch it:

- commit: `83fb95624b0439ee660c2679b43b38c8b63769cd`
- version: `1.4.0-main+83fb956`
- url: `https://tip.files.ghostty.org/83fb95624b0439ee660c2679b43b38c8b63769cd/libghostty-vt-source.tar.gz`
- sha256: `ed57ae9b95581c88f2614e976c1d3f146c02d443a3c26139200eb9de6e645eb4`
- licence: MIT (`ghostty/LICENSE`)

These are the same values in `ghostty-vt-sys`'s own `GHOSTTY.lock` (in the crate, under
`~/.cargo/registry/src/*/ghostty-vt-sys-0.8.0+*/GHOSTTY.lock`, or the registry's own copy of the
crate). Fetched, sha256-verified against that value, and extracted with nothing else changed but
steg's two patches (below) - no
`zig-pkg/` to remove, because the published tarball doesn't carry one; that directory only
appears as a build-time artifact once Zig's own package manager runs against this tree (see
below), and `ghostty-vt-sys`'s `build.rs` never copies it out of a `GHOSTTY_SOURCE_DIR` anyway
(its `copy_tree` skip-list names `zig-pkg` explicitly, alongside `.git`, `.zig-cache`,
`zig-cache` and `zig-out`). A handful of git-hosting dotfiles (`.github/`, `.gitmodules`,
`.gitignore`, `.gitattributes`, `.agents/`) were removed after extraction: they're git-hosting
metadata with nothing to do with building `libghostty-vt`, and a stray `.gitignore` inside a
vendored tree can silently hide files from `git status` in the outer repository, which is exactly
the kind of surprise a vendored copy should not introduce.

`.cargo/config.toml` points `GHOSTTY_SOURCE_DIR` here, so `ghostty-vt-sys`'s `build.rs` takes its
first lookup branch (a directory with `build.zig` at `GHOSTTY_SOURCE_DIR`) and never reaches the
download path.

### `ghostty-wrap-marks.patch`: joins only rows that are one line

The engine marks a row that wrapped (`wrap`) and the row it wrapped onto (`wrap_continuation`),
and keeps both when a program rewrites either by placing the cursor, erases or deletes on the
second, inserts characters, narrows or widens without reflow, scrolls a region up from under the
row above it, or clears a prompt on resize. It also marks a row as continuing when a wrap goes to
a side margin or stays on its row, and wraps whatever row is under a cursor whose wrap was left
pending over a scroll or a restore. steg joins two rows where both marks are set
(`crates/kernel/src/wrap.rs`), so it joined text that was not one line on the screen
(`copy-a-wrapped-line-as-one-line` C1; the owner chose the patch on 2026-12-29).

The patch:

- clears `wrap_continuation` when the cell at either side of a join is replaced or removed, other
  than by the wrap itself. The cell before the join is the last of the row's text: a column short
  of the edge where the last cell is the gap before a wide character, and half of a wide character
  takes the other half with it;
- clears it when a scrolled region discards the row its new top row continued, and when lines move
  inside side margins that reach an edge;
- has a wrap clear the mark under the row it leaves, and join only where the cell it leaves is
  still the one written in the last column (a saved cursor keeps which that was);
- clears `wrap` and `wrap_continuation` on every row when the width changes without reflow, and
  `wrap` on the last row a scrolled clear keeps above a screen with no scrollback;
- keeps the gap before a wide character as a gap when that character is written over another.

It errs towards keeping a break: a program that redraws only the second row of a line that did
wrap, as zsh and bash can while a command is typed across the edge, loses that join, and a wrap at
a side margin is never joined.

**Known limits, accepted by the owner on 2026-12-30** (pull request 536):

- A program that redraws only the changed cells of a row that really wrapped, leaving the cells at
  both sides of the join, can leave a join between two unrelated lines. Neovim with line numbers and
  a sign column does this on some screens. The patch keeps a join through a rewrite that leaves
  those cells alone, as `rewriting_part_of_the_first_row_keeps_the_line_one_line` and
  `rewriting_the_middle_of_both_rows_keeps_the_line_one_line` in `crates/kernel/src/terminal.rs`
  assert, and both tests stand.
- A real wrapped line in vim, less or nano is not joined, and nor is a command typed at a prompt
  past the edge.

Drag copy (`copy-a-wrapped-line-as-one-line` task 03) would join by default, so both limits are to
be reconsidered before it is built.

Reflow joins rows by `wrap`, which the patch leaves alone when it breaks a join by rewriting. So a
resize that reflows puts such rows on one row of the screen, as upstream does, and they are then
read as one line. Reflow also reads `wrap_continuation` (`PageList.zig`): a blank row that carries
it gets no row of its own, and it is counted when the cursor is placed. So where a wrapped line's
second row has been erased and there is text below, upstream pulls that text up onto the first row
on a resize (`abcdefghij` + `zz` becomes `abcdefghijzz`); patched, it stays on its own line, with
the cursor.

`crates/kernel/src/terminal/wrap_property.rs` runs random operations and checks every join after
each. Run it after any change here.

It changes `src/terminal/Terminal.zig` and `src/terminal/Screen.zig`, and each change is marked
`steg`. The API is unchanged, so the wrapper and its bindings are as they were.

It is applied first. Its proof is the kernel's tests of joined text
(`crates/kernel/src/terminal.rs`): on a new engine version, check it against every place that
version writes, removes or shifts cells.

### `ghostty-prompt-marks.patch`: a prompt mark erases and keeps nothing

A prompt mark (OSC 133) makes upstream's engine do two things beside marking the row. A resize
empties the prompt and input rows at the cursor, for a shell that draws them again
(`shell_redraws_prompt`, which `OSC 133;A;redraw=1` and a full reset turn on). Erasing the screen
while the last row with text is a prompt first scrolls it into history. steg's zsh marks every
prompt, and whatever sends a mark need not draw anything again, so neither may happen
(`move-through-scrollback-from-the-keyboard` R7, R17).

The patch passes `.prompt_redraw = .false` to the primary screen in `resize`, and removes the
heuristic from `eraseDisplay`'s `.complete` arm. `ED 22` (`.scroll_complete`), which a program asks
for by name, is as upstream has it. It changes only `src/terminal/Terminal.zig`, each change marked
`steg`, and not the API. Upstream's own Zig tests of the two behaviours, which steg does not run,
would fail against it.

To carry it over to a new engine version, apply it after the wrap patch, and check that `resize`
still has one place that decides the prompt redraw and that nothing else scrolls or empties rows
because of a mark. The kernel's tests of marked prompts (`crates/kernel/src/terminal.rs`) are the
proof.

### Editing the engine, and checking it

**The build does not watch the engine's source** (`ghostty-vt-sys`'s `build.rs`), so
`.cargo/config.toml` names each patch by its hash in `GHOSTTY_SOURCE_URL`, which that build does
watch and which it otherwise reads only to download the source. After editing the engine,
rewrite the patch the edit belongs to, from the repository's root. For an edit that belongs to
the last patch:

```sh
git diff --relative=third_party/ghostty <commit before the patch> -- third_party/ghostty \
    > third_party/ghostty-prompt-marks.patch
shasum -a 256 third_party/ghostty-prompt-marks.patch   # put this in .cargo/config.toml
```

For the wrap patch, take that diff in a tree without the prompt patch (`git apply --reverse
--directory=third_party/ghostty third_party/ghostty-prompt-marks.patch`), then apply it again.

`just test-tools` fails while the stamp or a patch does not match the source.

**Re-verifying the patches** is the fetch-and-verify above into a scratch directory, then, in that
pristine tree, `patch -p1 < third_party/ghostty-wrap-marks.patch` and
`patch -p1 < third_party/ghostty-prompt-marks.patch`. The tree must then equal
`third_party/ghostty/` but for the removed git dotfiles.

**A `zig-pkg/` directory can still reappear here, and must never be committed if it does.** It
is not written by `cargo build` (that copies this tree into `$OUT_DIR/src` first, skipping
`zig-pkg`, and builds there - see `build.rs`'s `copy_tree`), but by running `zig build` directly
against this directory, which is sometimes useful to verify the vendored tree offline without
going through cargo at all (e.g. the "refreshing" procedure below). Zig's own build runner
(`lib/compiler/Maker.zig`, `override_pkg_dir`) resolves the directory it extracts fetched
dependencies into, in order: `ZIG_LOCAL_PKG_DIR` if set, else `--system <dir>` if given, else
**`<build root>/zig-pkg`** - the build root being whatever directory `zig build` is run from.
Running `zig build` here with neither set (confirmed by experiment: a bare `zig build --help`
run from this directory populated exactly this) extracts every dependency it resolves into
`third_party/ghostty/zig-pkg/`, byte-identical to what's already vendored, compressed, at
`ghostty-vt-zig-deps/p/` - this is almost certainly how a 29 MB, 687-file copy of that content
ended up committed here once (found in review). `.gitignore` excludes `third_party/ghostty/zig-pkg/`
and `third_party/ghostty/.zig-cache/` as a second guard, but the real fix is at the cause: never
run `zig build` against this directory without also setting `ZIG_LOCAL_PKG_DIR` and `--cache-dir`
to somewhere outside it (the "refreshing" procedure below does this).

This doesn't reintroduce the surprise the paragraph above removed a vendored `.gitignore` to avoid:
that one could have hidden a file *git already tracked* from `git status` without anyone adding
it on purpose. These two root-level entries do the opposite - they stop an accidental `git add`
from tracking Zig's own build-time litter in the first place - and `git status`'s blind spot for
them is a known, named trade-off: checking for the directories directly (`test ! -d
third_party/ghostty/zig-pkg`), not `git status --porcelain`, is how this task's own recorded
proof confirms they're gone.

## `ghostty-vt-zig-deps/`

Separately: Zig's own package manager, resolving `ghostty/build.zig.zon`, fetches a handful of
its own dependencies over the network the first time a target is built - independent of whether
Ghostty's own source came from the network or from `GHOSTTY_SOURCE_DIR` above. Vendoring the
source tree does nothing about this; it is a second, independent network surface.

Building exactly what `ghostty-vt-sys`'s `build.rs` builds (`zig build -Demit-lib-vt
-Doptimize=ReleaseFast -Dsimd=true -Demit-xcframework=false -Demit-themes=false`, once per target
`deny.toml` checks: `aarch64-apple-darwin`, `x86_64-apple-darwin`) against an empty
`ZIG_GLOBAL_CACHE_DIR`, with network available, needs exactly these seven packages across both
targets combined - not the dozen or so `zig build --help` or a full Ghostty app build would also
fetch, which this target never uses:

| package | size | licence | licence file (inside the tarball) | why |
|---|---|---|---|---|
| `uucode-0.2.0-ZZjBPoGFVgCiflJNFc6Io8xzC67B6PA5bUkk4LT0kCxg` | 960 KB | MIT | `LICENSE.md` | direct, non-lazy dependency of ghostty's root `build.zig.zon` |
| `translate_c-2.0.0-Q_BUWltOBwBYABF84EUL208pIFeUIwbBs29FmVBaafN5` | 92 KB | MIT | `LICENSE` | fetched by `pkg/translate-c`'s own `build.zig.zon` (a local path dependency of the root) |
| `aro-0.0.0-JSD1QtuBNwCASyBtNF3pqTl_W3oAJQGEVyFAtrBSE_Pa` | 452 KB | MIT + Unicode-License-v3 | `LICENSE`, `LICENSE-UNICODE` | transitive dependency of `translate_c` above |
| `N-V-__8AAB0eQwD-…` (`zlib`) | 1.5 MB | zlib | `LICENSE` | anonymous package (no `build.zig.zon` of its own) |
| `N-V-__8AADYiAAB_…` (`pixels`) | 4 KB | CC0-1.0 | `LICENSE` | anonymous package |
| `N-V-__8AAGmZhABb…` (`highway`) | 3.4 MB | Apache-2.0 OR BSD-3-Clause | `LICENSE`, `LICENSE-BSD3` | anonymous package, SIMD - likely why `-Dsimd=true` pulls it in |
| `N-V-__8AAP5JWgCG…` (`wuffs`) | 756 KB | MIT OR Apache-2.0 | `LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE` | anonymous package |

All seven are permissive; nothing GPL or AGPL (R59 holds), checked by extracting each tarball
and reading its licence file(s) directly (`.claude/rules/licence.md`'s "checked by the repository's
check command, not by eye" is about `just check-licences`'s `cargo deny` pass over the Rust
dependency graph, which these aren't part of - they're Zig packages fetched by Zig's own package
manager, outside `cargo deny`'s reach, so this table is the record for them instead).

The last four have no human-readable name in `build.zig.zon` itself (Zig calls them by their
content hash alone, prefixed `N-V-`); their names above are read from `build.zig.zon.json`, which
pairs each hash with the name and URL Zig resolved it from. Which packages a `-Demit-lib-vt`
build needs is not the same list a `--help` invocation or a full Ghostty app build would fetch
(verified: running `--help` once pulled in over a dozen more, including GUI-only ones like
`vaxis` and `gtk4-layer-shell`, that a real `-Demit-lib-vt` build for either Darwin target never
touched) - this list is deliberately only what two real, complete builds asked for, nothing a
broader probe merely explored.

Each file is named by Zig's own content hash, matching `$ZIG_GLOBAL_CACHE_DIR/p/<hash>.tar.gz`
exactly, so the filename is its own integrity check - this mirrors Zig's real global package
cache layout, just rooted inside the repo instead of under `~/.cache/zig`. Kept as the compressed
tarballs Zig itself downloads, not pre-extracted: a clean rebuild from an empty `--cache-dir`
against exactly this `p/` directory, with no other changes, produces zero `info: fetching` output
and a working `libghostty-vt`, so Zig is content to extract them itself from this form - there is
no reason to also commit the extracted trees. `.cargo/config.toml` points `ZIG_GLOBAL_CACHE_DIR`
here.

**Why not `GHOSTTY_ZIG_SYSTEM_DIR` (`zig build --system <dir>`)**, the other knob `build.rs`
exposes for exactly this: tried first, and it crashes. Zig's own `--help` says `--system
[pkgdir]` "Disable package fetching; **enable all integrations**" - on this target it turned on
system integrations (freetype, harfbuzz, fontconfig, …) that `-Demit-lib-vt` never configures,
and every worker thread panicked with `reached unreachable code` (exit 134). Pre-populating
`ZIG_GLOBAL_CACHE_DIR` has no such side effect.

## `ghostty-vt-patched/`

The safe `ghostty-vt` crate (not `ghostty-vt-sys`; a different crate, the Rust wrapper
built on top of it) does not surface OSC 133's `D` step (a command's exit code) at all
in its public API, even though `ghostty-vt-sys` carries it
(`GHOSTTY_TERMINAL_OPT_SEMANTIC_PROMPT`) - checked by reading `ghostty-vt`'s own
`terminal.rs` in full, not by its absence from a search. TASK-1.79 needs it (doc-9 R14),
so this is a small patch to that crate, carried here as a vendored `path`
dependency (workspace root `Cargo.toml`'s `[patch.crates-io]`) rather than consumed
straight from crates.io.

Nor can its references step along a row: every cell is found again from the top of the
scrollback. Finding text in a pane reads whole rows (`a-window-to-work-in` R44), so a
second small patch adds that. A frame a program holds back with synchronised output is read
again without being updated (`trust-full-screen-programs` R7), which a third adds. Three files
are changed, one by each patch.

**Provenance**, read from the primary sources, not assumed:
- Crate: `ghostty-vt`, version `0.8.0+ghostty.1.4.0-main.83fb956`, licence Apache-2.0
  (`LICENSE`; `LICENSE-GHOSTTY`, MIT, covers only the bundled terminfo/shell-integration
  resources under `resources/`, not the crate's own Rust source).
- Repository and maintainer: `https://github.com/prabirshrestha/gpui-cn` - read directly
  from this crate's own `Cargo.toml` (`repository = "..."`) and independently confirmed
  against crates.io's owners API (`GET /api/v1/crates/ghostty-vt/owners`), which names
  the sole owner as GitHub user `prabirshrestha` (Prabir Shrestha). `ghostty-vt` is a
  sub-crate of that person's own GPUI UI-kit application, not a standalone
  terminal-engine project; worth knowing when judging how quickly an upstream
  contribution might be reviewed.
- Vendored from `~/.cargo/registry/src/*/ghostty-vt-0.8.0+ghostty.1.4.0-main.83fb956/`,
  with the registry-only files a vendored copy never needs removed (`Cargo.toml.orig`,
  `Cargo.lock`, `.cargo-ok`, `.cargo_vcs_info.json`); everything else copied unchanged.
  `crates/kernel/Cargo.toml` pins `ghostty-vt = "=0.8.0"` - not the full build-metadata
  string: semver build metadata is never part of a version *requirement* and cargo
  ignores it when matching (confirmed: writing it produces cargo's own warning,
  "includes semver metadata which will be ignored"), so `=0.8.0` is the real, and the
  most precise, constraint - it refuses any version but `0.8.0` itself, patched or not,
  which an unpatched future `0.8.1` would not satisfy. What actually selects the
  *patched* copy over crates.io's real `0.8.0` is the workspace root `Cargo.toml`'s
  `[patch.crates-io]` entry, not this requirement string on its own - that entry
  replaces every resolution of `ghostty-vt` from crates.io with the vendored copy
  outright, and the requirement only has to accept whatever version the vendored copy's
  own `Cargo.toml` declares. **What makes the patch stop applying, confirmed by
  experiment**: bumping the vendored copy's own declared version to something `=0.8.0`
  no longer accepts (tried a fake `0.8.1+test`) makes cargo print a warning naming the
  patch and saying it "was not used in the crate graph", then silently fall back to
  crates.io's real, unpatched `0.8.0` - the same would happen if the
  `[patch.crates-io]` entry were removed or misconfigured. That warning is easy to miss
  in a long build log, but the fallback is not survivable here regardless: unpatched
  `ghostty-vt` has no `Event::SemanticPrompt` variant, so `crates/kernel/src/
  terminal.rs`'s own code referencing it fails to compile outright - verified by running
  the bumped-version experiment through to a real compile error, not stopping at the
  warning.
- Checked whether the newer `ghostty-vt` 0.9.0 (`+ghostty-vt.1.0.1`, released
  2026-11-14) already wires this: it doesn't (same gap, read directly from its own
  `terminal.rs`), and it also switches `ghostty-vt-sys`'s whole vendoring model from
  "build Ghostty's own C/Zig source" (what `ghostty/` and `ghostty-vt-zig-deps/` above
  are for) to "link a prebuilt release artifact, falling back to a different, narrower
  source build" - adopting it would mean redoing this file's own `ghostty/`/
  `ghostty-vt-zig-deps/` sections for no benefit to the one gap this patch closes, so
  this stays on 0.8.0. A later upgrade is a separate, unrelated piece of work.

`Cargo.toml` is byte-identical to the registry's own normalized copy; the three files below,
and the crate's `README.md`, which lists them, are the only ones changed.

**The first patch**, `semantic-prompt.patch` (unified diff, `src/terminal.rs` only): wires
`GHOSTTY_TERMINAL_OPT_SEMANTIC_PROMPT` as a new `Event::SemanticPrompt` variant,
following the crate's own existing per-callback pattern (`cb_pwd_changed`) to the
letter - one more `install!(...)` line, one more `unsafe extern "C" fn`, reading three
plain `Copy` scalars (`kind`, `has_exit_code`, `exit_code`) out of the C struct and
pushing an owned event. `command`/`error` (the C struct's other two, string-typed
fields) are left out entirely: nothing in steg reads them, and leaving them out means
this patch never has to reason about their FFI string ownership at all.

**The second patch**, `row-ref.patch` (unified diff, `src/screen.rs` only): adds
`RowRef`. `RowRef::new` makes one `grid_ref` for a row and keeps the terminal's width and
borrow; `at_column` gives the `GridRef` of a column of it, changing only `x`, and
`Error::InvalidValue` for a column at or past the width.

That check is the safety. The engine's reference is a page, an `x` and a `y`
(`CGridRef`, `ghostty/src/terminal/c/grid_ref.zig`) and holds no width; the engine only
asserts the column (`getRowAndCell`, `page.zig`), which a release build leaves out. The
terminal's width alone is not enough: a reflow that failed part way can leave a page
narrower than the terminal (`PageList.pin`, `PageList.zig`). So the one lookup is of the
row's last column, which `pin` refuses on such a page, and every column below the width is
then inside it. A new engine version must be checked against all three before this patch is
carried over to it.

The patch has no `unsafe` of its own, but it is what the crate's `unsafe` reads rely on.

**The third patch**, `render-held.patch` (unified diff, `src/render.rs` only): adds
`RenderState::held`, which gives the `Snapshot` of the last update without updating again.
The engine's render hold callback updates a state at the moment a frame is complete, and
`crates/kernel/src/terminal.rs` reads that frame back for as long as the hold lasts. It adds
no `unsafe`: a `Snapshot` is the borrow of the state that `update` already returns.

The rest is about all three patches. They add no unsafe code to any of steg's own crates: `ghostty-vt` is a dependency, not a
workspace member (`Cargo.toml`'s `[workspace] members` list does not name it), so none
of this repository's own lints - `undocumented_unsafe_blocks`,
`crates/kernel/clippy.toml`'s I/O bans, `crates/kernel/src/lib.rs`'s
`#![forbid(unsafe_code)]` - apply to it, the same as they don't today for the unpatched
crate, which already does plenty of unsafe FFI work throughout these files. The
first patch's own four lines of `unsafe` (`shared_from_userdata(ud)`, already used by every
other callback in the file; `&*event`, the same shape `cb_clipboard_write`'s `&*write`
already uses) carry a `// SAFETY:` comment following that crate's own convention.

**The changed-file notices** (Apache License 2.0, section 4: "You must cause any
modified files to carry prominent notices stating that You changed the files") are at
the top of `ghostty-vt-patched/src/terminal.rs`, `ghostty-vt-patched/src/screen.rs` and
`ghostty-vt-patched/src/render.rs` themselves, each naming what changed in it and pointing back here.

**Re-verifying the patches are exactly what they claim, mechanically, not by reading them**,
from the repository's root. Cargo never downloads a crate that is replaced by a path, so a
machine that has only built steg has no pristine copy in its registry; step 1 gets one.
```sh
# 1. The pristine crate as crates.io serves it. The checksum is the one in
#    crates.io's own index (https://index.crates.io/gh/os/ghostty-vt):
name=ghostty-vt-0.8.0+ghostty.1.4.0-main.83fb956
pristine=$(mktemp -d)
curl -sSfL -o "$pristine/$name.crate" "https://static.crates.io/crates/ghostty-vt/$name.crate"
echo "a293a2cc510ce39728e04c35e0dd7797bacb60944fa26c2d3d5f7297529c50a4  $pristine/$name.crate" | shasum -a 256 -c
tar xzf "$pristine/$name.crate" -C "$pristine"

# 2. It differs from the vendored copy only by the registry-only files
#    (never vendored), the three patch files, README.md, and the three changed
#    source files, src/render.rs, src/screen.rs and src/terminal.rs:
diff -rq "$pristine/$name" third_party/ghostty-vt-patched

# 3. Each committed patch, applied to its pristine file, gives the vendored
#    file byte for byte. All three diffs are empty:
patch "$pristine/$name/src/terminal.rs" < third_party/ghostty-vt-patched/semantic-prompt.patch
diff -u "$pristine/$name/src/terminal.rs" third_party/ghostty-vt-patched/src/terminal.rs
patch "$pristine/$name/src/screen.rs" < third_party/ghostty-vt-patched/row-ref.patch
diff -u "$pristine/$name/src/screen.rs" third_party/ghostty-vt-patched/src/screen.rs
patch "$pristine/$name/src/render.rs" < third_party/ghostty-vt-patched/render-held.patch
diff -u "$pristine/$name/src/render.rs" third_party/ghostty-vt-patched/src/render.rs
```

**Dropping the patches, once upstream has the same things**: this directory and the
workspace root `Cargo.toml`'s `[patch.crates-io]` entry go only when no patch is
needed; bump `crates/kernel/Cargo.toml`'s `ghostty-vt` pin then. While one is still needed,
delete only each other's `.patch` file, restore its source file from the pristine crate, and
correct the notice in the file that stays changed.

`row-ref.patch` can go once upstream has a reference that steps along a row with the column
checked, or a row's cells in one call. `crates/kernel/src/find.rs` is its only user.

`render-held.patch` can go once upstream can read a render state without updating it.

For `semantic-prompt.patch`, once upstream wires the same callback, update
`crates/kernel/src/terminal.rs`'s `command_mark_from` to read the real
`ghostty_vt::terminal::Event`'s new variant (its exact shape is not guaranteed to match
this patch's `SemanticPromptEvent`/`SemanticPromptKind` - that function is the one
place that would need to change, not anything that calls `Terminal::take_command_marks`
downstream, since `CommandMark` is steg's own type either way).

**Proposing this upstream**: raised on TASK-1.79 as something the engineer may want to
open against `prabirshrestha/gpui-cn` - not opened by this task.

## Refreshing `ghostty/` or `ghostty-vt-zig-deps/`

A newer `ghostty-vt-sys` release pins a newer Ghostty commit in its own `GHOSTTY.lock`. To move
to it: read the new commit/version/sha256/url from that lock file, repeat the fetch-and-verify
above into `ghostty/`, apply both patches again (above), and rebuild `-Demit-lib-vt` against it with an **empty**
`ZIG_GLOBAL_CACHE_DIR` and network allowed once - the error messages name exactly which packages
are missing, the same way building against this pin did. Re-derive `ghostty-vt-zig-deps/` from
whatever that run actually asks for across both Darwin targets; a newer Ghostty commit is not
guaranteed to need the same seven.

Whenever this rebuild (or any other `zig build` invocation) runs with this directory as its
build root - rather than through `cargo build`, which always builds from a copy under
`$OUT_DIR/src` - also set `ZIG_LOCAL_PKG_DIR` to somewhere outside this tree (a `/tmp` directory,
or the gitignored `target/`), and `--cache-dir` likewise. Leaving either at its default writes
into `ghostty/zig-pkg/` or `ghostty/.zig-cache/`, inside the vendored, committed tree - the
mistake the paragraph above this table exists to flag. Don't point `ZIG_GLOBAL_CACHE_DIR`
straight at the committed `ghostty-vt-zig-deps/` either, for the same reason `justfile`'s
`zig-deps-seeded` recipe doesn't: Zig writes its own compiled-artifact cache (`b/`, `h/`, `o/`,
`z/`) there too, alongside the fetched packages under `p/`. Copy the tarballs into a scratch
global-cache directory first, same as that recipe does. For example:

```sh
rm -rf /tmp/ghostty-refresh-out /tmp/ghostty-refresh-cache /tmp/ghostty-refresh-pkg /tmp/ghostty-refresh-global-cache
mkdir -p /tmp/ghostty-refresh-global-cache/p
cp third_party/ghostty-vt-zig-deps/p/*.tar.gz /tmp/ghostty-refresh-global-cache/p/
cd third_party/ghostty
for t in aarch64-macos x86_64-macos; do  # Zig's own target names (build.rs's zig_target); one -Dtarget per invocation - it isn't multi-valued
  ZIG_GLOBAL_CACHE_DIR=/tmp/ghostty-refresh-global-cache ZIG_LOCAL_PKG_DIR=/tmp/ghostty-refresh-pkg "$ZIG" \
    build -Demit-lib-vt -Doptimize=ReleaseFast -Dsimd=true -Dtarget=$t -Dcpu=baseline \
    -Demit-xcframework=false -Demit-themes=false \
    --prefix /tmp/ghostty-refresh-out --cache-dir /tmp/ghostty-refresh-cache
done
cd ../..
git status --porcelain third_party  # must print nothing
```
