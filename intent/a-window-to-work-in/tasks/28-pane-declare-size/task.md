---
kind: task
step: 4
delivers: []
size: 5
---
# Task: A pane declares its own size, independent of the tab's ratio

Cut by the orchestrator, standing in for the owner (an architecture decision, 2026-12-22), from
task 04's own review: task 04 was started and its builder correctly stopped before writing any
code, on a contradiction between that task's own text and the API. Verified directly, before any
of this is built:

- `tab.declare-size`'s own dispatch (`crates/server/src/connection.rs:805-844`) resolves its
  `target` as a tab (`dispatch::target_tab`, `crates/server/src/dispatch/lookup.rs:109-118`), and
  calls `Runtime::declare_size` (`crates/server/src/runtime/input.rs:423-441`), which calls
  `Tree::declare_size(client, tab: TabId, size: Size)` (`crates/kernel/src/tree.rs:1573-1594`) -
  one `Size` for the whole tab, no `PaneId` anywhere in the call. `Tree::size_changed`
  (`tree.rs:565-573`) then reports every leaf's own size as `tab_ref.layout().leaf_sizes(size)` -
  `Layout::leaf_sizes` (`crates/sdk/src/layout.rs:208-223`, `:469-495`) divides that one total by
  each split's own ratio, with no gap subtracted. There is no way, today, for one pane in a
  multi-pane tab to have a size independent of this ratio division - naming a pane as the wire
  target instead of a tab does not change what `Tree::declare_size` records, since the method has
  nowhere to put a per-pane value at all.
- Task 04's own text ("send `declare_size` per pane's own `pane_target`, not the tab's") assumed
  this already worked, or could be made to by changing which target string reaches the same
  method. It cannot: every pane's own declare call would each overwrite the one tab-wide size in
  turn, and the kernel would re-derive every leaf's size from whichever ran last, by ratio -
  the exact "last write wins" bug task 03's own pull request already disclosed as the interim
  state this task is meant to close, not a fix for it. And since ratio math (no gap) and pixel
  math (a gap subtracted) genuinely diverge for ordinary window sizes (task 03's own "ratio rule"
  finding), task 04's own proof that each pane's reported size must match `pane_rectangles`' own
  prediction cannot pass this way, for any split tab, except by coincidence.
- Giving one pane an independently-recorded size is kernel and server work - `crates/app` may not
  depend on either (`.claude/rules/architecture.md`; `boundaries.toml`'s `[steg-app]`) - so this
  cannot be built inside task 04's own files. It is cut here instead, the same reason tasks 25 to
  27 were cut from task 03's own review before it: a capability the app needs is added to the API
  first.

**The decision (the orchestrator, standing in for the owner).** The client that draws the panes
is the authority on each pane's size, and the API gains a way to say so. Pixels, gaps and padding
belong to the client; the server's ratio arithmetic cannot know them, so no choice of one tab size
can make every leaf come out right. The API gains `pane.declare-size`: the same shape as
`tab.declare-size` (same parameters for the size, same per-client semantics, same validation and
floor), with a pane as its target. In the kernel a leaf's effective size is its own declared size
when a client has declared one, and otherwise what it is today: its share of the tab's declared
size by ratio, if the tab has one, or no size at all if it does not - exactly as every leaf
behaves today, before any declaration. `tab.declare-size` is unchanged and remains the fallback (a
client that does not draw panes itself, such as a script, keeps working exactly as now; a newly
split pane has the ratio size until the drawing client declares its own). A pane's own size needs
no whole to exist first: it is that pane's size, full stop, whether or not the tab has one of its
own - a rule that made the order of two calls load-bearing would be a trap for every future client
(a per-pane call that fails, or silently stores nothing, because another call has not landed yet),
and nothing in the kernel needs the whole to honour a part. A pane's declaration lives as long as
the tab's does for that client (cleared when that client detaches or disconnects, and when the
pane closes), and where several clients have declared, it is resolved by whatever rule the tab's
sizes already use. It is additive: nothing shipped changes shape (`.claude/rules/sdk.md`).

**Three things checked against their sources before this was cut, as the decision asked, none of
which collided:**

1. **How several clients' declared tab sizes are resolved today, and whether the same rule makes
   sense per pane.** `Client` (`crates/kernel/src/client.rs`) already keeps each client's own,
   separate `declared: Vec<(TabId, Size)>` - every client's own last-declared value survives
   independently; only the tab's one *effective* size (`Tab::size`, what `leaf_sizes` divides)
   is shared, and it is always whichever size `Tree::latest_client(session)`
   (`tree.rs:1727-1739`, the client with the freshest activity tick in that session) last
   declared. Switching which client is latest snaps the tab's effective size to that client's own
   remembered value (`Tree::reapply_latest`, `tree.rs:610-654`) - decision-6's own words: "the
   latest client wins... each terminal takes the size it would have in the client most recently
   active." Mirroring this per pane - a pane's own effective size is whichever size the tab's own
   latest client declared *for that pane*, each client's own per-pane value kept independently the
   same way - is the direct generalisation of the existing rule, not a new one.
2. **Whether `docs/spec/doc-2 - Spec-CLI.md` (R32 to R35, the method-list document with
   requirement numbers) forbids a size being declared per tab only.** It does not. Its own
   `tab declare-size` rows (lines 116, 299) describe that one method; nothing in R32 to R35 says a
   size can only ever be declared per tab. `docs/spec/doc-15 - Spec-domain.md`'s own R91 ("a
   terminal has one size... the client most recently active... wins") and decision-6 are both
   phrased per-terminal (per-pane), not per-tab, and state an invariant - exactly one size in
   effect at a time, decided by the latest client - that a per-pane declaration satisfies exactly
   as the tab-wide one does today. No requirement needs replacing; the new method's own rows are
   added to doc-2 in this task instead (below).
3. **`cli-design`, and how `tab.declare-size` appears in the CLI.** `tab declare-size` is a "verb
   one noun owns" row (doc-2 lines 116, 299): target `tab`, flags `--columns`/`--rows` (both
   required, above zero), prints nothing on success. `pane declare-size` mirrors it exactly -
   `cli-design`'s own rule that a verb is "used for every noun it applies to," not invented twice.
   Commands are generated from the API description (R32) - nothing in `crates/steg/src/cli/`
   names `declare-size` by hand (grepped directly: zero hits), so the new command needs no CLI
   code of its own, only the description below and doc-2's own reference rows.

## What to build

**`crates/sdk/src/description/methods/pane.rs`: the method itself.** A new `Method`, mirroring
`tab.rs`'s own `tab.declare-size` entry (`tab.rs:214-246`) exactly in shape: `name: method("pane",
"declare-size")`, `params: vec![target("The pane to declare a size for. Defaults to the current
pane"), flag("columns", ValueKind::Integer, true, "The declared width, in whole cells. Must be at
least 1"), flag("rows", ValueKind::Integer, true, "The declared height, in whole cells. Must be
at least 1")]`, `returns: Returns::Nothing`, `errors: vec![ErrorCode::BadRequest,
ErrorCode::NoSuchTarget, ErrorCode::AmbiguousTarget]`, `follows: Follows::Nothing`, `since:
VERSION`. `summary`/`details` state the effective-size rule in the same words `tab.declare-size`'s
own `details` states R91/decision-6 in, citing this task's own architecture decision instead of
TASK-1.114's plan.

**`crates/kernel/src/client.rs`: a client's own per-pane declarations, alongside its per-tab
ones.** `Client` gains `declared_panes: Vec<(PaneId, Size)>`, started empty in `Client::new`
alongside `declared`. Three methods, each the exact mirror of the per-tab one already there:
`declared_pane_size(&self, pane: PaneId) -> Option<Size>` (mirrors `declared_size`, `:89-96`),
`declare_pane_size(&mut self, pane: PaneId, size: Size)` (mirrors `declare_size`, `:98-110`), and
`forget_pane(&mut self, pane: PaneId)` (mirrors `forget_tab`, `:136-140`) - dropping this client's
own declared size for `pane`, called wherever this client stops viewing that pane (below), the
per-pane equivalent of `forget_tab`'s own "a closed tab's declared size is meaningless." A
disconnecting client is already removed from the tree whole (`Tree::disconnect_client`,
`tree.rs:1473-1489`, `self.clients.remove(position)`), so "cleared... when that client
disconnects" needs no extra code - it is already true of every field `Client` owns, this one
included.

**`crates/kernel/src/tree.rs`: where a client stops viewing one pane, and where every client
forgets a closed one.** `Tree::stop_viewing` (`:1532-1551`, a client detaching from one pane)
calls `client_mut.forget_pane(pane)` alongside the existing `client_mut.stop_viewing(pane)` -
"cleared... when that client detaches." `forget_pane_everywhere` (`:662-666`, called from
`close_pane` "regardless of whether it cascades") calls `client.forget_pane(pane)` alongside the
existing `client.stop_viewing(pane)`, for every client - "cleared... when the pane closes."

**`crates/kernel/src/tree.rs`: `SizeChanged` itself, and the effective-size rule, in
`size_changed`.** `SizeChanged` (`:106-118`) carries a leaf's size as a bare `Size` today, which
assumed a tab total always exists to divide - it does not, once a pane's own declaration needs
none. Both size-carrying fields become optional: `pub size: Option<Size>` (the tab's own declared
size, if it has one) and `pub panes: Vec<(PaneId, Option<Size>)>` (each leaf's own effective size,
if it has one at all). `crates/server/src/runtime/input.rs::apply_size_changed_locked`'s own loop
(`:446-452`) skips a leaf whose effective size is `None` - nothing to resize it to - instead of
resizing every named pane unconditionally:

```rust
pub(super) fn apply_size_changed_locked(state: &mut State, change: &SizeChanged) {
    for &(pane, size) in &change.panes {
        if let (Some(handle), Some(size)) = (state.panes.get(&pane), size) {
            let _ = handle.resize(size.columns(), size.rows());
        }
    }
}
```

`size_changed` itself (today, `:565-573`) takes a `size: Size` parameter and divides it for every
leaf unconditionally - it changes to read `Tab::size()` itself, as `Option<Size>`, and resolve
each leaf independently:

```rust
fn size_changed(&self, tab: TabId) -> SizeChanged {
    let tab_ref = self.tab_by_id(tab).expect("caller already confirmed this tab exists");
    let tab_size = tab_ref.size();
    let ratio_sizes: Vec<(PaneId, Size)> = tab_size
        .map(|size| tab_ref.layout().leaf_sizes(size))
        .unwrap_or_default();
    let session = self.session_id_owning_tab(tab).expect("tab exists, so its own session does");
    let latest = self.latest_client(session).ok().flatten();
    let panes = tab_ref
        .layout()
        .leaves()
        .into_iter()
        .map(|pane_id| {
            let declared = latest
                .and_then(|client| self.client(client))
                .and_then(|client| client.declared_pane_size(pane_id));
            let ratio = ratio_sizes
                .iter()
                .find(|(id, _)| *id == pane_id)
                .map(|(_, size)| *size);
            (pane_id, declared.or(ratio))
        })
        .collect();
    SizeChanged {
        tab,
        size: tab_size,
        panes,
        viewers: self.viewers_of_tab(tab_ref),
    }
}
```

Each leaf resolves on its own, exactly the decision's own words: its own declaration, else its
ratio share if the tab has a declared size, else no size at all. `latest` is found once per call
and reused for every leaf, not re-looked-up per pane. Every existing caller of the old two-argument
`size_changed(tab, size)` drops the now-unused `size` it would have passed: `Tree::declare_size`'s
own last line (`:1573-1594`, `Ok(self.size_changed(tab, size))`, the `size` it just applied via
`set_tab_size` two lines above) becomes `Ok(self.size_changed(tab))` - the tab's own size is read
back inside the new `size_changed` itself, not threaded through by the caller any more.
`tab_sizes_now` (`:587-591`, `self.tab_by_id(tab)?.size()?` then `self.size_changed(tab, size)`)
loses the parameter it no longer passes and its own early `?` on "no declared size yet" - a tab can
now be reported on (every leaf resolving to its own declaration or `None`) even with no tab-wide
size of its own, so `tab_sizes_now` becomes `pub fn tab_sizes_now(&self, tab: TabId) ->
Option<SizeChanged> { self.tab_by_id(tab).map(|_| self.size_changed(tab)) }` - `None` now means
only "no such tab," never "no declared size yet."

**`crates/kernel/src/tree.rs`: `reapply_latest` resolves every viewed tab afresh, not only one
with a tab-wide declaration of its own.** Today (`:618-656`), a tab is skipped outright
(`let Some(size) = ... client.declared_size(tab) else { continue; }`) unless the new latest client
has itself declared a *tab-wide* size for it - wrong now, since that same client's own *per-pane*
declarations can still become effective the moment it becomes latest, with no tab-wide change at
all. The tab-wide reapply stays (`set_tab_size` only when the new latest has its own tab-wide
declaration and it differs from the tab's current one), but every viewed tab is now reported,
unconditionally, through `self.size_changed(tab)` - its own per-leaf resolution picks up the new
latest client's per-pane declarations regardless of whether its tab-wide one changed, or exists at
all:

```rust
fn reapply_latest(&mut self, session: SessionId) -> Vec<SizeChanged> {
    let Ok(Some(latest)) = self.latest_client(session) else {
        return Vec::new();
    };
    let viewed_tabs: Vec<TabId> = { /* unchanged */ };
    let mut changes = Vec::new();
    for tab in viewed_tabs {
        if let Some(size) = self.client(latest).and_then(|client| client.declared_size(tab)) {
            let current = self.tab_by_id(tab).and_then(Tab::size);
            if current != Some(size) {
                self.set_tab_size(tab, size).expect("tab just found via this client's own viewing list exists");
            }
        }
        changes.push(self.size_changed(tab));
    }
    changes
}
```

Reporting every viewed tab, not only one whose tab-wide size actually changed, is a deliberate
widening, not an oversight: a tab where nothing at all changed now reports the exact same
`SizeChanged` it would have anyway, and `apply_size_changed_locked`'s own `handle.resize(...)`
calls are idempotent against an unchanged size - simpler to reason about than tracking, per leaf,
whether *this specific* recompute actually differs from the last one reported, which nothing
before this task needed to do and this task does not need to add.

**`crates/kernel/src/tree.rs`: `Tree::declare_pane_size`, the mirror of `Tree::declare_size`
(`:1573-1594`), succeeding whether or not the tab has a declared size of its own.** A new public
method:

```rust
pub fn declare_pane_size(
    &mut self,
    client: ClientId,
    pane: PaneId,
    size: Size,
) -> Result<SizeChanged, Error> {
    if self.client(client).is_none() {
        return Err(Error::ClientNotFound(client));
    }
    let tab = self.tab_id_owning_pane(pane).ok_or(Error::PaneNotFound(pane))?;
    let session = self.session_id_owning_tab(tab).expect("tab existence just checked above");
    let viewed = self.sessions_viewed(client).expect("checked above");
    if !viewed.contains(&session) {
        return Err(Error::ClientNotViewingPane { client, pane });
    }

    let tick = self.tick();
    let client_mut = self.client_mut(client).expect("checked above");
    client_mut.declare_pane_size(pane, size);
    client_mut.record_activity(session, tick);

    Ok(self.size_changed(tab))
}
```

No check on the tab's own size at all - this pane's own declaration is recorded and this client
becomes latest regardless, the same way `Tree::declare_size` already applies a tab-wide size with
no floor check, ever (R100's last clause). No new `Error` variant is needed: every refusal this
method can give already exists (`ClientNotFound`, `PaneNotFound`, `ClientNotViewingPane`).
Declaring is itself activity (R91, decision-6), the same as declaring a tab's size, so this client
becomes the new latest in the session unconditionally - stated directly in the test list below,
not left implicit.

**`crates/kernel/src/tab.rs`: `Tab::size`'s own doc comment is stale the moment this lands, and
is corrected in the same change.** Today (`:181-195`) it reads as *the* size, in whole cells, that
"any client has" declared; once a leaf can have its own effective size with no tab-wide one at
all, `Tab::size` is only the ratio basis every leaf without its own declaration falls back to -
its doc comment says so, in those words, rather than leaving a reader to find out from
`size_changed`'s own body that "the tab's size" and "a pane's own effective size" are no longer
the same claim.

**`crates/server/src/connection.rs`: dispatch.** `"pane.declare-size"` joins the intercepted list
next to `"tab.declare-size"` (`:805-844` is the model; this needs the same `ClientId`, for the
same structural reason the comment above that match already states), with the identical
`param_i64`/range-check shape, calling a new `Runtime::declare_pane_size` instead of
`Runtime::declare_size`.

**`crates/server/src/runtime/input.rs`: `Runtime::declare_pane_size`, the mirror of
`Runtime::declare_size` (`:423-441`).** Resolves `target` with `dispatch::target_pane` (already
built, `lookup.rs:122-131`) instead of `target_tab`, calls `Tree::declare_pane_size`, and
`apply_size_changed_locked` on the result exactly as `declare_size` already does - this is what
actually resizes each pane's own `handle` (`:446-452`, `handle.resize(size.columns(),
size.rows())`) to its own effective size, the same call `declare_size`'s own change already
drives, now also reached from the per-pane path.

**`docs/spec/doc-2 - Spec-CLI.md`: the new command's own rows**, added to both tables in the same
change, citing this task: the "Verbs one noun owns" overview row (after `tab declare-size`, line
116) - `| `pane declare-size` | Declare the caller's own size for the target pane, in columns and
rows | Nothing |` - and the detailed row (after `tab declare-size`, line 299) - `| `pane
declare-size` | pane | `--columns`, `--rows`, both required and above zero. The size is the
calling client's for that pane; a pane's effective size is its own declared size once declared,
and the tab's ratio share otherwise (decided by the orchestrator on 2026-12-22, task
28-pane-declare-size) |`.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.
- A departure in how something is proved, or a detail of the build, is recorded on the pull
  request under its own heading, not by a task amendment (the owner's change of 2026-12-22);
  local checks (`just check`, both `asdlc` checks) are the merge gate, CI is not waited on, and
  the tree is never edited while a run of this task's own is going.

## Proof

Through a real server, in a new file, `crates/server/tests/pane_declare_size.rs` - the shape
`pane_send.rs`'s own module doc describes: its own small, self-contained handshake/call/attach
helpers, a real pty, no double. Each of the seven behaviours below has its own test and its own
negative control that can fail - posted on the pull request as a failing run (the behaviour's own
guard removed or inverted as a scratch edit) then a passing one, never only described:

1. **Two panes, two sizes, two real resizes.** A tab split once (two panes); the declaring client
   calls `pane.declare-size` for each with a different size; `pane.show`/`pane.list` on each
   reports back its own declared size, not the other's or a ratio-derived one; the pane's own real
   program (for example a `stty size`-reporting one, the same convention `a-window-to-work-in`
   task 04's own proof uses) is resized to that exact size once per declare - proven by reading
   the program's own output after each, not only the API's own reply. Control: the "own size, not
   the other's" assertion, with the two panes' declared sizes swapped in the test's own
   expectation - shown to fail (this is the control for "each reports its own," not for the
   mechanism twice).
2. **An undeclared sibling keeps its ratio size.** Same split tab; only one of the two panes has
   its own size declared; the other still reports its ratio-derived share of the tab's own
   declared size, unchanged. Control: declare the "undeclared" one too (even the same ratio
   value) and show the assertion that it was never declared (e.g. that `Client::declared_panes`
   or the server's own reported source was never touched for it) now fails, proving the test
   really distinguishes "never declared" from "declared, and happens to equal the ratio."
3. **A pane's own size needs no tab-wide size to exist.** A fresh tab, split once (two panes),
   with no `tab.declare-size` ever called for it; the declaring client calls `pane.declare-size`
   for one of the two panes only. That pane's own `pane.show`/`pane.list` reports its own declared
   size, and its own real program is resized to it (the same proof shape as test 1); its
   undeclared sibling reports no size at all - never a ratio share (there is no tab-wide size to
   divide), never an error. Control: `Tree::declare_pane_size` scratch-edited to refuse when
   `Tab::size()` is `None` (the refusal this task's own first draft proposed and the owner
   overruled, restored only as this one control) - shown to make the `pane.declare-size` call
   itself fail, storing nothing and resizing nothing, for a tab with no declared size, which the
   real test's own assertion (the declaring pane's program *is* resized, with no tab-wide size
   ever declared) catches directly.
4. **A tab-wide re-declaration does not clobber a pane's own, in either order.** The tab's own
   size is declared (a `tab.declare-size` call, a window resize in miniature) once a pane already
   has its own declared size, in both orders relative to that pane's own declaration (tab-wide
   then per-pane, and per-pane then tab-wide - the first is `a-window-to-work-in` task 04's own
   stated order, the second proves the guarantee does not secretly depend on it, now that neither
   call can refuse for lack of the other): the pane's own reported size is the pane's own declared
   value either way, and a sibling with no declaration of its own re-derives by ratio from the new
   tab total either way. Control: the per-pane lookup in `size_changed` removed (falling straight
   through to the ratio share, or to nothing when the tab has none) - shown to make the declared
   pane's own size change with the tab's, which the real assertion catches, in both orderings.
5. **Detaching drops the declaration; the ratio size returns.** A client with its own per-pane
   declaration detaches (`pane.detach`) from that pane (while the tab itself, and the pane, keep
   existing - a sibling or another client still views it); the next read of that pane's own size
   is the ratio share again, not the stale declared one. Control: `forget_pane` not called from
   `stop_viewing` - shown to leave the stale declared size in effect after detach.
6. **A closed pane refuses cleanly; nothing is written.** `pane.declare-size` against a pane id
   that has since closed returns `NoSuchTarget` (`Error::PaneNotFound`, mapped the same way every
   other vanished target already is), and the calling client's own `declared_panes` gains no entry
   for it - checked directly, not inferred from the error alone. Control: the pane-existence check
   moved to after the client's own record is written - shown to leave a dangling entry the real
   assertion catches.
7. **An old client, declaring only the tab, behaves byte for byte as before.** A client that never
   calls `pane.declare-size` at all - only `tab.declare-size`, the existing call every client
   before this task already makes - sees every leaf's size exactly as `leaf_sizes`' own ratio
   division already reports today, for a tab no other client has declared a per-pane size in.
   This is the additive guarantee (`.claude/rules/sdk.md`) proven directly, not assumed: the same
   assertions an existing `tree.rs` unit test already makes for `declare_size` (`leaf_sizes_sum_
   exactly_to_the_total_on_an_uneven_ratio`-style, cited for precedent) reproduced here through
   the real server. Control: `size_changed`'s own `declared.or(ratio)` changed to
   `declared.or(ratio).or(Some(Size::new(1, 1)))` (a sentinel standing in for "nothing declared,
   nothing to fall back to") - this old, tab-only client's own reported sizes are wrong too, not
   only an undeclared sibling's, proving this test really exercises the ratio-fallback path every
   client, old or new, depends on whenever it has not itself declared a given pane's own size -
   not merely that the new code is never reached for a client that never calls the new method.

## Done when

- `pane.declare-size` is described in `crates/sdk/src/description/methods/pane.rs`, with the same
  shape `tab.declare-size` has, and reaches the CLI with no hand-written command code (confirmed
  by running `steg pane declare-size --help` against a built binary and reading its own
  `--columns`/`--rows` flags, not assumed from the description alone).
- `Client` carries each client's own per-pane declared sizes, mirroring its per-tab ones exactly
  (`declared_pane_size`/`declare_pane_size`/`forget_pane`), cleared on detach from that pane, on
  that pane's own close, and (for free, already true) on the client's disconnect.
- `SizeChanged.size` and `SizeChanged.panes`'s own element become `Option<Size>`; each leaf
  resolves independently in `Tree::size_changed` - its own declaration, else its ratio share if
  the tab has a declared size, else `None` - with no dependency on whether the tab itself has one.
  `apply_size_changed_locked` skips a leaf whose resolved size is `None`. `tab_sizes_now` reports
  a tab that exists regardless of whether it has a declared size of its own.
- `Tree::reapply_latest` reports every tab the new latest client views, not only one whose
  tab-wide declaration changed - a per-pane declaration from that same client can become
  effective with no tab-wide change at all.
- `Tree::declare_pane_size` records a client's own size for one pane and makes that client the
  tab's latest (the same activity rule `declare_size` already follows), succeeding whether or not
  the tab has a declared size of its own - no new `Error` variant, no refusal tied to the tab's
  own size.
- `pane.declare-size` is dispatched the same way `tab.declare-size` is (intercepted before
  `dispatch`, for the same `ClientId` reason), resolving its target as a pane
  (`dispatch::target_pane`), with the same `1..=u16::MAX` range check on `columns`/`rows`.
- `docs/spec/doc-2 - Spec-CLI.md` names `pane declare-size` in both of `tab declare-size`'s own
  tables, citing this task's own decision.
- Every one of the seven behaviours above has its own test through a real server and its own
  negative control, posted on the pull request as a failing run then a passing one.
- `tab.declare-size`'s own existing kernel unit tests (`tree.rs`) keep checking exactly the same
  values they check today (the same sizes, the same ratio splits, the same floor behaviour) -
  `SizeChanged.panes`'s own element type changing from `(PaneId, Size)` to `(PaneId, Option<Size>)`
  forces every one of them to wrap its own expected value in `Some(...)`, mechanically, the same
  edit at every call site a type change always needs; this is not "editing a test to make it pass"
  in the sense `.claude/rules/testing.md` forbids (changing what is checked to dodge a real
  failure) - nothing any existing test verifies is weakened, loosened or removed.
- `just test` passes (it selects the affected crates itself; this change must select at least
  `steg-sdk`, `steg-kernel` and `steg-server`), posted on the pull request.
- Both `asdlc` checks pass at the final commit.
