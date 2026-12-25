---
kind: task
step: 2
delivers: []
size: 3
---
# Task: The side bar's components are in steg-ui and the gallery

## What to build

**Do not build this until Bruk says so** (spec C3, `intent/put-the-bar-on-the-side/spec.md`). Merging this task accepts its wording; it is not permission to build.

Read first: `intent/put-the-bar-on-the-side/spec.md` (the requirements this delivers) and step 2 of `intent/put-the-bar-on-the-side/plan.md`.

The design is the Design artifact of decision-10, read with the Artifact tool. The spec and plan cite version `1798168242-fe7a`: `project/App.dc.html` (`nav`, "Sessions and tabs"), the "Session row" card of `project/Molecules.dc.html`, "Bar, on the side" of `project/Organisms.dc.html`. Invent no visual value; where the design is silent, say so on the pull request.

Groundwork for steps 3 and 4: the side bar's components in `crates/ui`, shown in the gallery. Nothing the app draws changes.

- `crates/ui/src/molecules/session_row.rs` (new), added to `molecules/mod.rs`. From the "Session row" card: padding 8px before and 4px after, a 12px chevron with 6px after it, a name at weight 600 open and 500 closed, two 22px slots, a + that is muted until the row is under the pointer, a 14px muted x, the open row's session tint, the hover fill under the pointer and the quiet fill while pressed. Rows are 30px high.
- `crates/ui/src/molecules/tab.rs`: a side form of `tab::render`, full width, 28px before the title, with the same single slot at its right end, so a later task reuses `tabs::ring` and the rule for which pane's status shows.
- `crates/ui/src/organisms/bar.rs`: the side arrangement. 232px wide; padding none above, 10px at each side and below; a 40px strip for the traffic lights; the two 24px buttons 4px apart with 10px below them; the "Sessions" header (22px high, padding 8px before, 4px after, 6px below, label 11px weight 600 capitals muted) with its 22px +; the rows 2px apart. No fill of its own. No colour swatch and no "steg local" words (spec C5).
- `crates/ui/src/atoms/icon.rs`: a chevron pointing right (`M6 3.5L10.5 8 6 12.5`) and the two bar icons on a 16 viewBox, each a `rect x=1.5 y=2.5 width=13 height=11 rx=3` at 0.35 opacity plus "Bar on the side" `M4.5 2.5h1.75v11H4.5a3 3 0 0 1-3-3v-5a3 3 0 0 1 3-3z`, or "Bar on top" `M4.5 2.5h7a3 3 0 0 1 3 3v1h-13v-1a3 3 0 0 1 3-3z`. `project/IconSet.dc.html` is not exported under `design/`, which is why the paths are here.
- `crates/ui/gallery/main.rs`: show each of the above.

`nav.side` sizes are already in `crates/ui/design/foundations.json`; read values the design names as tokens by those names.

## Done when

- The gallery shows the session row (open and closed), the side tab, the side arrangement, the right chevron and both bar icons.
- The pull request carries a still of each, checked against the cited design cards.
- Nothing the app draws changes, and `just check` passes.
