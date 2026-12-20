# steg-ui

The app's components and the design's named values (doc-17): pure interface, with nothing
of steg's domain in it. Organised as foundations, atoms, molecules and organisms, by the
test each level sets (doc-17). Holds the gallery (R124), the program that shows every
component in every state, light and dark, and is the source of the image every UI pull
request shows.

- May depend on: `gpui`, `gpui_platform`, and nothing of steg's (`boundaries.toml`'s `[steg-ui]`).
- May not depend on: `steg-sdk`, `steg-kernel`, `steg-server`, or `steg` - this package does
  no I/O and knows nothing of a session, tab, pane or client (R117, R118).
- A level uses only the levels before it: organisms use molecules, atoms and foundations;
  molecules use atoms and foundations; atoms use foundations; foundations use nothing of
  this crate (R119). Not yet a check `just check` runs - TASK-1.94 adds it.
- Every colour, size, radius, duration and font a *component* uses is a named value from
  foundations, never a literal (R120). The gallery is not a component of the four levels,
  but since TASK-1.93 it draws everything it shows - every swatch, ramp, type sample,
  spacing bar and corner - from `foundations` by name as well, the same as any real
  component would, and has no colour literal of its own, test or otherwise: `Theme::
  with_default_session` reaches the default session colour through a `Theme`, never a
  bare `Hsla`. `check-foundations-public-surface`
  (`tools/src/steg_tools/foundations_public_surface.py`, part of `just check`) enforces
  this: it refuses a `pub fn` outside `impl Theme` whose declared return type is spelled
  `Hsla` or `gpui::Hsla` - stated limits, not assumed complete: a `pub const` of the
  colour type, a renamed import of it, or a type alias for it all reach a bare colour
  unseen, since the check matches on spelling, not on what the type actually is. And
  `hex_of` (display only, `foundations::hex_of`)
  lives in `foundations` along with its own round-trip tests, which do need a literal hex
  to assert against - `crates/ui/src/foundations/**` is the one path TASK-1.94's
  colour-literal check always exempts, so this needs no carve-out from anyone later.
  Confirmed directly, not assumed: `steg-ui-colours` run from TASK-1.94's own branch
  against this crate's tree with the gallery's temporary exemption removed entirely finds
  nothing (recorded on TASK-1.93).
- Tests: `just test` runs this crate's tests when a change touches it; `just check-packages`
  builds and tests every package alone, including this one (both its `src/` lib and its
  `gallery` binary - compiling the binary is cheap and proves nothing opens a window by
  itself; nothing in `cargo build`/`cargo test` ever executes it).
- The gallery: `just run-gallery` opens it; `STEG_GALLERY_THEME=dark just run-gallery` opens
  it in the other state; `t` toggles live. `just capture-gallery` captures both states to
  `target/gallery/{light,dark}.png` with no person at the screen - but it needs the
  invoking terminal to already hold a one-time, interactive Screen Recording permission
  grant (System Settings → Privacy & Security → Screen Recording), the same kind of
  one-time setup as installing Xcode's command-line tools. Without it, the recipe fails
  outright rather than attaching a blank or wrong image to a pull request. This recipe is
  never part of `just check`: the gallery stays on OS-level `screencapture` by design - it
  shows every component in every state, not a running session, which is unrelated to what
  the capture tool needs and gives no reason to move it to headless capture - and GitHub's
  hosted macOS runner cannot grant the Screen Recording permission that needs anyway
  (SIP-protected, re-imaged per job), so CI only ever compiles the gallery, never runs it.
- Full spec: `docs/spec/doc-17`.
