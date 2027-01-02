//! The gallery (doc-17, R124): a program in this crate that shows every component this
//! package holds, in every state the design draws, light and dark. TASK-1.91's
//! placeholder proved the window opens, the light/dark switch works, and
//! `just capture-gallery` can get a picture of it with no person at the screen - all
//! three still hold. TASK-1.93 replaces the placeholder's own literal colours with
//! `steg_ui::foundations`: every colour, size, radius, duration and font this file
//! draws comes from a named foundations value, same as any real component would
//! (TASK-1.94's colour-literal check will refuse anything else here once it lands).
//!
//! What it shows, each from `foundations` by its own design name: every colour as a
//! swatch, light and dark; the two ramps; the type sizes; the spacing steps; the four
//! corners; both terminal themes' 16 ANSI colours; and - as plain `name: value` rows,
//! "Other named values" - every one of the data file's 54 names (AC#4) that isn't
//! already a swatch, bar or sample above (`faint`, `tint`, the rest of `type` and
//! `sizes`, `motion.status-fade`, `focus_ring`), so a reviewer can find *every* design
//! name somewhere in this image, not only the ones that draw naturally as a picture.
//!
//! The only thing in `steg-ui` that calls `gpui::Application::run`; `src/` never opens a
//! window, and nothing in `cargo build`/`cargo test` executes this file's `main`.

use gpui::{
    App, Context, FocusHandle, Focusable, Hsla, KeyDownEvent, Pixels, Render, TitlebarOptions,
    Window, WindowBounds, WindowOptions, div, linear_color_stop, linear_gradient, prelude::*, px,
    size,
};
use steg_ui::atoms::icon::IconKind;
use steg_ui::atoms::status::{Motion, Status};
use steg_ui::atoms::{button, group_label, icon, icon_button, swatch, tooltip};
use steg_ui::foundations::{
    self, Appearance, FOCUS_RING_DESCRIPTION, FONT_TERMINAL_DESCRIPTION, FONT_UI_DESCRIPTION,
    MOTION_STATUS_FADE_DESCRIPTION, NAV_SIDE_DESCRIPTION, NAV_TOP, NAV_TOP_DESCRIPTION,
    OVERLAY_LAYOUT_DESCRIPTION, PALETTE_DESCRIPTION, PALETTE_INPUT, PANE_CAPTION_DESCRIPTION,
    PANE_GAP, PANE_GAP_DESCRIPTION, RADIUS_INNER, RADIUS_ROUND, RADIUS_SURFACE, RADIUS_TRACK,
    ROW_GAP_DESCRIPTION, SPACE, SPLIT_LAYOUT_DESCRIPTION, STACK_GAP_DESCRIPTION,
    STATUS_RING_DESCRIPTION, TAB_WIDTH, TAB_WIDTH_DESCRIPTION, TERMINAL_DESCRIPTION,
    TRACK_LAYOUT_DESCRIPTION, Theme, UI_BODY, UI_LABEL, UI_SMALL, WASH_LAYOUT_DESCRIPTION,
};
use steg_ui::molecules::{
    empty_result, name_field, palette_input, palette_row, pane_caption, session_chip, session_row,
    split_handle, tab,
};
use steg_ui::organisms::{bar, palette};

/// Read the gallery's initial appearance from `STEG_GALLERY_THEME` ("light" or "dark",
/// any case). Anything else, including unset, is light - `just capture-gallery` sets
/// this explicitly for both of its runs, so it never relies on this default; a person
/// running `just run-gallery` by hand gets a predictable start instead of an error over
/// a typo.
fn appearance_from_env(value: Option<&str>) -> Appearance {
    match value.map(str::to_ascii_lowercase).as_deref() {
        Some("dark") => Appearance::Dark,
        Some(_) | None => Appearance::Light,
    }
}

/// Every named colour this gallery shows, paired with its own `Theme` method
/// (crates/ui/design/foundations.json's `colours` and `colour_aliases`) - plus `tint`
/// and `scrim`'s own colour component, which belong here rather than in "Other named
/// values" (review #4: a colour wants a swatch and its hex, not debug text). `tint`
/// and `scrim` carry their own opacity in the design (review #5) - stated in the name
/// itself, since that's the one property `colour_swatch` doesn't otherwise show.
fn colour_entries(theme: &Theme) -> Vec<(String, Hsla)> {
    let (tint_colour, tint_opacity) = theme.tint();
    let scrim = theme.scrim();
    vec![
        ("surface.ground".to_string(), theme.surface_ground()),
        ("surface.pane".to_string(), theme.surface_pane()),
        ("surface.raised".to_string(), theme.surface_raised()),
        ("surface.overlay".to_string(), theme.surface_overlay()),
        ("fill.hover".to_string(), theme.fill_hover()),
        ("fill.quiet".to_string(), theme.fill_quiet()),
        ("outline".to_string(), theme.outline()),
        ("text".to_string(), theme.text()),
        ("text.secondary".to_string(), theme.text_secondary()),
        ("text.muted".to_string(), theme.text_muted()),
        ("ramp.1 violet".to_string(), theme.ramp_1_violet()),
        ("ramp.2 pink".to_string(), theme.ramp_2_pink()),
        ("ramp.3 red".to_string(), theme.ramp_3_red()),
        ("ramp.4 orange".to_string(), theme.ramp_4_orange()),
        ("ramp.5 amber".to_string(), theme.ramp_5_amber()),
        ("ramp.6 green".to_string(), theme.ramp_6_green()),
        ("session.blue".to_string(), theme.session_blue()),
        ("track".to_string(), theme.track()),
        ("blocked".to_string(), theme.blocked()),
        ("done".to_string(), theme.done()),
        ("error".to_string(), theme.error()),
        (format!("tint @ {:.0}%", tint_opacity * 100.0), tint_colour),
        (
            format!("scrim @ {:.0}%", scrim.opacity * 100.0),
            scrim.colour,
        ),
    ]
}

/// The 16 ANSI colours of one terminal theme, named the way `AnsiColours` lists them.
fn ansi_entries(ansi: &foundations::AnsiColours) -> Vec<(&'static str, Hsla)> {
    vec![
        ("black", ansi.black),
        ("red", ansi.red),
        ("green", ansi.green),
        ("yellow", ansi.yellow),
        ("blue", ansi.blue),
        ("magenta", ansi.magenta),
        ("cyan", ansi.cyan),
        ("white", ansi.white),
        ("bright_black", ansi.bright_black),
        ("bright_red", ansi.bright_red),
        ("bright_green", ansi.bright_green),
        ("bright_yellow", ansi.bright_yellow),
        ("bright_blue", ansi.bright_blue),
        ("bright_magenta", ansi.bright_magenta),
        ("bright_cyan", ansi.bright_cyan),
        ("bright_white", ansi.bright_white),
    ]
}

/// Every design name not already shown as a swatch, bar or sample elsewhere in this
/// gallery (AC#4: every one of the 54 names findable somewhere in the image) - `faint`,
/// the rest of `type` and `sizes`, `motion.status-fade` and `focus_ring` (`tint` and
/// `scrim` moved to `colour_entries` - a colour gets a swatch, not text). Each value
/// reads its generated `*_DESCRIPTION` - the design's own words ("width 232px, ..."),
/// never a Rust debug dump of struct/field syntax (team lead's review of the first
/// capture). The three groups whose one colour field is excluded from their own
/// `_DESCRIPTION` (`status.ring`, `track.layout`, `focus_ring`) name the already-shown
/// colour their field equals, rather than drawing it a second time.
fn other_named_values(theme: &Theme) -> Vec<(&'static str, String)> {
    vec![
        ("faint", format!("{}", theme.faint())),
        ("wash", format!("{}", theme.wash())),
        ("wash.pane", format!("{}", theme.wash_pane())),
        ("wash.raised", format!("{}", theme.wash_raised())),
        ("wash.layout", WASH_LAYOUT_DESCRIPTION.to_string()),
        ("font.ui", FONT_UI_DESCRIPTION.to_string()),
        ("font.terminal", FONT_TERMINAL_DESCRIPTION.to_string()),
        ("terminal", TERMINAL_DESCRIPTION.to_string()),
        ("nav.side", NAV_SIDE_DESCRIPTION.to_string()),
        ("nav.top", NAV_TOP_DESCRIPTION.to_string()),
        ("tab.width", TAB_WIDTH_DESCRIPTION.to_string()),
        ("pane.gap", PANE_GAP_DESCRIPTION.to_string()),
        ("pane.caption", PANE_CAPTION_DESCRIPTION.to_string()),
        ("palette", PALETTE_DESCRIPTION.to_string()),
        (
            "status.ring",
            format!("{STATUS_RING_DESCRIPTION}, track colour = track"),
        ),
        ("row.gap", ROW_GAP_DESCRIPTION.to_string()),
        ("stack.gap", STACK_GAP_DESCRIPTION.to_string()),
        (
            "track.layout",
            format!("{TRACK_LAYOUT_DESCRIPTION}, fill colour = tint"),
        ),
        ("split.layout", SPLIT_LAYOUT_DESCRIPTION.to_string()),
        ("overlay.layout", OVERLAY_LAYOUT_DESCRIPTION.to_string()),
        (
            "motion.status-fade",
            MOTION_STATUS_FADE_DESCRIPTION.to_string(),
        ),
        (
            "focus_ring",
            format!("{FOCUS_RING_DESCRIPTION}, colour = session"),
        ),
    ]
}

/// One colour: a border so a colour close to the window's own background still reads
/// as its own swatch, and its design name beneath it. `with_hex` also shows the
/// colour's own hex, via `foundations::hex_of` (review #4: a colour wants a swatch
/// *and* its hex, not just a name) - skipped for the 21-wide terminal theme rows,
/// where this screen's own height is the binding constraint (every row already
/// named, every hex still one `hex_of` call away from any of them).
fn colour_swatch(
    name: impl Into<String>,
    colour: Hsla,
    label_colour: Hsla,
    border: Hsla,
    with_hex: bool,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(2.0))
        .child(
            div()
                .w(px(44.0))
                .h(px(28.0))
                .rounded(RADIUS_INNER)
                .border_1()
                .border_color(border)
                .bg(colour),
        )
        .child(
            div()
                .text_size(px(9.0))
                .text_color(label_colour)
                .child(name.into()),
        )
        .when(with_hex, |swatch| {
            swatch.child(
                div()
                    .text_size(px(9.0))
                    .text_color(label_colour)
                    .child(foundations::hex_of(colour)),
            )
        })
}

/// A titled section: a heading in the design's label style, then its own content.
fn section(title: &'static str, label_colour: Hsla, content: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .text_size(UI_LABEL.size)
                .text_color(label_colour)
                .child(title.to_uppercase()),
        )
        .child(content)
}

/// A ramp's stops, drawn as gradients and marked by percentage - not hard bands
/// (team lead's review: "the design's ramps are gradients between named stops").
/// gpui 0.2.2's own `linear_gradient` takes exactly two stops at a time
/// (`color.rs`'s `LinearColorStop`, a fixed `[_; 2]`), so an N-stop ramp is N-1
/// adjacent two-stop gradients, each sized to its own share of the bar's width.
fn ramp_gradient(
    stops: &[(f32, Hsla)],
    width: Pixels,
    height: Pixels,
    muted: Hsla,
) -> impl IntoElement {
    let bar = div()
        .flex()
        .h(height)
        .w(width)
        .rounded(RADIUS_INNER)
        .children(stops.windows(2).map(|pair| {
            let (from_pct, from_colour) = pair[0];
            let (to_pct, to_colour) = pair[1];
            div()
                .w(width * ((to_pct - from_pct) / 100.0))
                .h_full()
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(from_colour, 0.0),
                    linear_color_stop(to_colour, 1.0),
                ))
        }));
    let legend = div()
        .flex()
        .justify_between()
        .w(width)
        .children(stops.iter().map(|(pct, _)| {
            div()
                .text_size(px(9.0))
                .text_color(muted)
                .child(format!("{pct:.0}%"))
        }));
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(bar)
        .child(legend)
}

/// One terminal theme, labelled by its own design name, its base colours (background,
/// the inactive background, foreground, the cursor - always the session colour - and
/// selection) and its 16 ANSI colours, each a swatch with its own hex (team lead's
/// review: "label the rows and add the base colours").
fn terminal_theme_row(
    label: &'static str,
    theme: &foundations::TerminalTheme,
    muted: Hsla,
    border: Hsla,
) -> impl IntoElement {
    let mut entries = vec![
        ("bg", theme.bg),
        ("bg_inactive", theme.bg_inactive),
        ("fg", theme.fg),
        ("cursor (session)", theme.cursor),
        ("selection", theme.selection),
    ];
    entries.extend(ansi_entries(&theme.ansi));
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(div().text_size(px(10.0)).text_color(muted).child(label))
        .child(
            div().flex().flex_wrap().gap(px(4.0)).children(
                entries
                    .into_iter()
                    .map(|(name, colour)| colour_swatch(name, colour, muted, border, false)),
            ),
        )
}

/// One demo cell: `content`, then its own label beneath, the same vertical shape
/// `colour_swatch` already gives a colour - a component wants the same treatment, not a
/// different one invented for this section.
fn labeled(label: impl Into<String>, content: impl IntoElement, muted: Hsla) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(4.0))
        .child(content)
        .child(
            div()
                .text_size(px(9.0))
                .text_color(muted)
                .child(label.into()),
        )
}

/// Every state `project/Molecules.dc.html`'s own "Tab" story draws (its own "States"
/// section, read directly) - `a-window-to-work-in` task 12's own pull request names each
/// one against that story's own label, so a reviewer can line this row up against the
/// artifact page by page.
fn tab_gallery(theme: &Theme, muted: Hsla, cx: &mut Context<Gallery>) -> impl IntoElement + use<> {
    struct Entry {
        label: &'static str,
        title: &'static str,
        selected: bool,
        hovered: bool,
        pressed: bool,
        focus_ring: bool,
        status: Option<Status>,
        width: Pixels,
    }
    let entries = [
        Entry {
            label: "at rest",
            title: "tests",
            selected: false,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: None,
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "under the pointer",
            title: "tests",
            selected: false,
            hovered: true,
            pressed: false,
            focus_ring: false,
            status: None,
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "pressed",
            title: "tests",
            selected: false,
            hovered: false,
            pressed: true,
            focus_ring: false,
            status: None,
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "keyboard focus",
            title: "tests",
            selected: false,
            hovered: true,
            pressed: false,
            focus_ring: true,
            status: None,
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "selected",
            title: "tests",
            selected: true,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: None,
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "selected, under the pointer",
            title: "tests",
            selected: true,
            hovered: true,
            pressed: false,
            focus_ring: false,
            status: None,
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "with a status",
            title: "tests",
            selected: false,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: Some(Status::Running { progress: 62.0 }),
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "with a status, under the pointer",
            title: "tests",
            selected: false,
            hovered: true,
            pressed: false,
            focus_ring: false,
            status: Some(Status::Running { progress: 62.0 }),
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "blocked",
            title: "tests",
            selected: false,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: Some(Status::Blocked { progress: 40.0 }),
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "done",
            title: "tests",
            selected: false,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: Some(Status::Done),
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "error",
            title: "tests",
            selected: false,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: Some(Status::Error { progress: 80.0 }),
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "running, progress unknown",
            title: "tests",
            selected: false,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: Some(Status::RunningUnknown),
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "a bell rang",
            title: "tests",
            selected: false,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: Some(Status::Bell),
            width: TAB_WIDTH.usual,
        },
        // `project/Molecules.dc.html`'s own "Tab" story, Sizes table, read directly:
        // three rows, 72/120/240px, each with a status ring so the slot's own width
        // budget is visible alongside the title's own truncation point.
        Entry {
            label: "compact (72px): the least a tab may be",
            title: "integration-tests",
            selected: false,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: Some(Status::Running { progress: 62.0 }),
            width: TAB_WIDTH.min,
        },
        Entry {
            label: "regular (120px): the default",
            title: "tests",
            selected: false,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: Some(Status::Running { progress: 62.0 }),
            width: TAB_WIDTH.usual,
        },
        Entry {
            label: "full (up to 240px): when the title needs it",
            title: "integration-tests",
            selected: false,
            hovered: false,
            pressed: false,
            focus_ring: false,
            status: Some(Status::Running { progress: 62.0 }),
            width: TAB_WIDTH.max,
        },
    ];
    div()
        .flex()
        .flex_wrap()
        .gap(px(12.0))
        .children(entries.into_iter().enumerate().map(|(index, entry)| {
            let id = format!("gallery-tab-{index}");
            labeled(
                entry.label,
                tab::render(
                    id,
                    entry.title,
                    entry.selected,
                    entry.hovered,
                    entry.pressed,
                    entry.focus_ring,
                    entry.status.map(|status| (status, Motion::STILL)),
                    entry.width,
                    cx.focus_handle(),
                    theme,
                    |_, _, _| {},
                    |_, _, _| {},
                    |_, _, _| {},
                    None,
                    None,
                ),
                muted,
            )
        }))
}

/// `project/Atoms.dc.html`, "Tooltip": shown beside an icon, with a shortcut and without one, and
/// half faded.
fn tooltip_gallery(theme: &Theme, muted: Hsla) -> impl IntoElement + use<> {
    let shown = [
        ("on a button", "Split right  \u{2318}D", 1.0),
        ("no shortcut", "Close tab", 1.0),
        ("fading", "Split right  \u{2318}D", 0.5),
    ];
    let drawn = shown.map(|(label, text, opacity)| {
        let button = icon_button::render(
            format!("gallery-tooltip-{label}"),
            IconKind::SplitVertical,
            pane_caption::CONTROL_SIZE,
            icon_button::State::UnderPointer,
            theme,
            |_, _, _| {},
        );
        let beside = div()
            .flex()
            .items_center()
            .gap(tooltip::GAP)
            .child(button)
            .child(tooltip::render(text, opacity, theme));
        labeled(label, beside, muted)
    });
    div().flex().gap(px(24.0)).children(drawn)
}

/// The states of `project/Atoms.dc.html`'s "Icon button" that are built, at the bar's size.
fn icon_button_gallery(theme: &Theme, muted: Hsla) -> impl IntoElement {
    let states = [
        ("at rest", icon_button::State::AtRest),
        ("under the pointer", icon_button::State::UnderPointer),
        ("pressed", icon_button::State::Pressed),
        ("cannot be used", icon_button::State::CannotBeUsed),
    ];
    div()
        .flex()
        .gap(px(12.0))
        .children(states.map(|(label, state)| {
            labeled(
                label,
                icon_button::render(
                    label,
                    IconKind::Plus,
                    NAV_TOP.tab_height,
                    state,
                    theme,
                    |_, _, _| {},
                ),
                muted,
            )
        }))
}

/// The states of `project/Atoms.dc.html`'s "Button" that are built, one of them with its "Key cap".
fn button_gallery(theme: &Theme, muted: Hsla) -> impl IntoElement {
    let states = [
        ("at rest", icon_button::State::AtRest, None),
        (
            "with its key",
            icon_button::State::AtRest,
            Some("\u{2318}N"),
        ),
        ("under the pointer", icon_button::State::UnderPointer, None),
        ("pressed", icon_button::State::Pressed, None),
        ("cannot be used", icon_button::State::CannotBeUsed, None),
    ];
    div()
        .flex()
        .gap(px(12.0))
        .children(states.map(|(label, state, keys)| {
            labeled(
                label,
                button::render(
                    gpui::SharedString::from(format!("gallery-button-{label}")),
                    IconKind::Plus,
                    "New session",
                    keys.map(Into::into),
                    state,
                    theme,
                    |_, _, _| {},
                ),
                muted,
            )
        }))
}

/// The states of `project/Molecules.dc.html`'s "Split handle" that are built, each way, between
/// two areas at the card's own sizes.
fn split_handle_gallery(theme: &Theme, muted: Hsla) -> impl IntoElement + use<> {
    let states = [
        ("at rest", split_handle::State::AtRest),
        ("under the pointer", split_handle::State::UnderPointer),
        ("while dragging", split_handle::State::Dragged),
    ];
    let area = |colour| div().flex_1().rounded(RADIUS_TRACK).bg(colour);
    let (raised, pane) = (theme.surface_raised(), theme.surface_pane());
    let gap = PANE_GAP.resting;
    div()
        .flex()
        .gap(px(12.0))
        .children((0_u64..).zip(states).map(|(place, (label, state))| {
            let across = split_handle::render(
                ("across", place),
                split_handle::Direction::Across,
                state,
                theme,
            );
            let down =
                split_handle::render(("down", place), split_handle::Direction::Down, state, theme);
            let card = || div().w(px(150.0)).h(px(64.0)).flex();
            let drawn = div()
                .flex()
                .gap(px(12.0))
                .child(
                    card()
                        .child(area(raised))
                        .child(div().w(gap).h_full().child(across))
                        .child(area(pane)),
                )
                .child(
                    card()
                        .flex_col()
                        .child(area(raised))
                        .child(div().h(gap).w_full().child(down))
                        .child(area(pane)),
                );
            labeled(label, drawn, muted)
        }))
}

/// Every state `project/Molecules.dc.html`'s own "Pane caption" story draws, its own
/// "Try it"/"Stories" sections read directly, plus the one state the design itself never
/// draws: an active caption with its own controls hidden (`pane_caption`'s own module
/// doc, top, on why `show_controls` exists and what the design is silent on) - labelled
/// here exactly as that, not presented as something the artifact shows.
fn pane_caption_gallery(theme: &Theme, muted: Hsla) -> impl IntoElement + use<> {
    struct Entry {
        label: &'static str,
        directory: Option<&'static str>,
        active: bool,
        status: Option<Status>,
        show_controls: bool,
        width: Pixels,
    }
    let full = px(400.0);
    let entries = [
        Entry {
            label: "active",
            directory: Some("~/src/steg"),
            active: true,
            status: None,
            show_controls: true,
            width: full,
        },
        Entry {
            label: "not active, quiet",
            directory: Some("~/src/steg"),
            active: false,
            status: None,
            show_controls: true,
            width: full,
        },
        Entry {
            label: "running, 62%",
            directory: Some("steg-kernel"),
            active: false,
            status: Some(Status::Running { progress: 62.0 }),
            show_controls: true,
            width: full,
        },
        Entry {
            label: "active and running, 62%",
            directory: Some("steg-kernel"),
            active: true,
            status: Some(Status::Running { progress: 62.0 }),
            show_controls: true,
            width: full,
        },
        Entry {
            label: "running, progress unknown",
            directory: Some("~/src/steg"),
            active: false,
            status: Some(Status::RunningUnknown),
            show_controls: true,
            width: full,
        },
        Entry {
            label: "waiting for you, at 40%",
            directory: Some("~/src/pluto"),
            active: false,
            status: Some(Status::Blocked { progress: 40.0 }),
            show_controls: true,
            width: full,
        },
        Entry {
            label: "finished, not yet looked at",
            directory: Some("~/src/steg"),
            active: false,
            status: Some(Status::Done),
            show_controls: true,
            width: full,
        },
        Entry {
            label: "failed, at 80%",
            directory: Some("~/src/steg"),
            active: false,
            status: Some(Status::Error { progress: 80.0 }),
            show_controls: true,
            width: full,
        },
        Entry {
            label: "a bell rang",
            directory: Some("~/src/steg"),
            active: false,
            status: Some(Status::Bell),
            show_controls: true,
            width: full,
        },
        Entry {
            label: "full (360px+): title, directory, status, four buttons",
            directory: Some("steg-kernel"),
            active: true,
            status: Some(Status::Running { progress: 62.0 }),
            show_controls: true,
            width: px(400.0),
        },
        Entry {
            label: "regular (<360px): drops the directory",
            directory: Some("steg-kernel"),
            active: true,
            status: Some(Status::Running { progress: 62.0 }),
            show_controls: true,
            width: px(330.0),
        },
        Entry {
            label: "narrow (<260px): drops the status bar too",
            directory: Some("steg-kernel"),
            active: true,
            status: Some(Status::Running { progress: 62.0 }),
            show_controls: true,
            width: px(240.0),
        },
        Entry {
            label: "compact (<200px): title and close only",
            directory: Some("steg-kernel"),
            active: true,
            status: Some(Status::Running { progress: 62.0 }),
            show_controls: true,
            width: px(160.0),
        },
        Entry {
            label: "active, no controls - not drawn by the design; plan step 11's own \"no control is drawn before it works\"",
            directory: Some("~/src/steg"),
            active: true,
            status: None,
            show_controls: false,
            width: full,
        },
    ];
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .children(entries.into_iter().map(|entry| {
            labeled(
                entry.label,
                pane_caption::render(
                    if entry.status.is_some() {
                        "cargo test"
                    } else {
                        "zsh"
                    },
                    entry.directory.map(Into::into),
                    entry.active,
                    entry.status.map(|status| (status, Motion::STILL)),
                    move |kind| {
                        let button = icon_button::render(
                            gpui::SharedString::from(format!("{} {kind:?}", entry.label)),
                            kind,
                            pane_caption::CONTROL_SIZE,
                            icon_button::State::AtRest,
                            theme,
                            |_, _, _| {},
                        );
                        entry.show_controls.then(|| button.into_any_element())
                    },
                    entry.width,
                    theme,
                ),
                muted,
            )
        }))
}

/// `project/States.dc.html`, "Renaming a tab or a session": a tab's name and a session's, all
/// selected, each in a box the size the card draws; then a caret within a name, a composition,
/// a name cleared, and a name too long for its field.
fn name_field_gallery(theme: &Theme, muted: Hsla) -> impl IntoElement + use<> {
    let long = "integration tests of the whole server";
    let end = long.len();
    // What is drawn under each, then the text, caret, selection, marked range and width.
    let states = [
        ("a tab", "integration", 11, 0..11, None, px(170.0)),
        ("a session", "steg", 4, 0..4, None, px(154.0)),
        ("a caret", "integration", 5, 5..5, None, px(170.0)),
        (
            "composing",
            "tests nihon",
            11,
            11..11,
            Some(6..11),
            px(170.0),
        ),
        ("empty", "", 0, 0..0, None, px(170.0)),
        ("long, at its end", long, end, end..end, None, px(170.0)),
        ("long, at its start", long, 0, 0..0, None, px(170.0)),
    ];
    let states = states.map(|(label, text, caret, selection, marked, width)| {
        let field = name_field::render(
            format!("gallery-name-field-{label}"),
            text,
            caret,
            selection,
            marked,
            width,
            theme,
            |_, _, _| {},
        );
        // The card's boxes: `height: 30px; width: 180px; border-radius: 8px`.
        let around = div()
            .w(px(180.0))
            .h(NAV_TOP.tab_height)
            .flex()
            .items_center()
            .rounded(RADIUS_INNER)
            .bg(theme.surface_raised())
            .pl(SPACE[5] - name_field::PADDING)
            .child(field);
        labeled(label, around, muted)
    });
    div().flex().flex_wrap().gap(px(12.0)).children(states)
}

/// The bar organism: a track of tabs, `project/Molecules.dc.html`'s own "Tab" story's own
/// "Try it" demo - the first real export `organisms/mod.rs` gains (this task's own plan
/// step 10 text).
fn bar_gallery<'a>(theme: &'a Theme, cx: &mut Context<Gallery>) -> impl IntoElement + use<'a> {
    let tabs = [
        ("shell", true, None),
        ("tests", false, Some(Status::Running { progress: 62.0 })),
        ("agent", false, Some(Status::Blocked { progress: 40.0 })),
        ("build", false, Some(Status::Done)),
    ];
    let elements = tabs
        .into_iter()
        .enumerate()
        .map(|(index, (title, selected, status))| {
            tab::render(
                format!("gallery-bar-tab-{index}"),
                title,
                selected,
                false,
                false,
                false,
                status.map(|status| (status, Motion::STILL)),
                TAB_WIDTH.usual,
                cx.focus_handle(),
                theme,
                |_, _, _| {},
                |_, _, _| {},
                |_, _, _| {},
                None,
                None,
            )
            .into_any_element()
        })
        .chain([icon_button::render(
            "gallery-bar-new-tab",
            IconKind::Plus,
            NAV_TOP.tab_height,
            icon_button::State::AtRest,
            theme,
            |_, _, _| {},
        )
        .into_any_element()]);
    let name = bar::open_name("steg", px(52.0), theme, None).into_any_element();
    let chips = [("asdlc", px(60.0)), ("homelab", px(78.0))];
    let chips = chips.into_iter().map(|(name, width)| {
        session_chip::render(
            format!("gallery-bar-chip-{name}"),
            name,
            false,
            false,
            width,
            cx.focus_handle(),
            theme,
            |_, _, _| {},
        )
    });
    let track = bar::render(std::iter::once(name).chain(elements).collect(), theme);
    div()
        .flex()
        .items_center()
        .gap(bar::CHIP_GAP)
        .child(track)
        .children(chips)
        .child(icon_button::render(
            "gallery-bar-new-session",
            IconKind::Plus,
            NAV_TOP.tab_height,
            icon_button::State::AtRest,
            theme,
            |_, _, _| {},
        ))
}

/// The width of a row of the side bar: the bar's, less its padding (the cards' 212px).
const SIDE_ROW: Pixels = px(212.0);

/// `project/Molecules.dc.html`, "Session row": its states, and a name too long for the row.
fn session_row_gallery(
    theme: &Theme,
    muted: Hsla,
    cx: &mut Context<Gallery>,
) -> impl IntoElement + use<> {
    // The label, the name, then open, under the pointer, pressed and with keyboard focus.
    let states = [
        ("closed", "homelab", [false, false, false, false]),
        (
            "closed, under the pointer",
            "homelab",
            [false, true, false, false],
        ),
        ("closed, pressed", "homelab", [false, false, true, false]),
        ("keyboard focus", "homelab", [false, true, false, true]),
        ("open", "steg", [true, false, false, false]),
        (
            "open, under the pointer",
            "steg",
            [true, true, false, false],
        ),
        (
            "a long name",
            "integration tests of the whole server",
            [false, false, false, false],
        ),
    ];
    let drawn = states.map(|(label, name, [open, hovered, pressed, focus_ring])| {
        let row = session_row::render(
            format!("gallery-session-row-{label}"),
            name,
            open,
            hovered,
            pressed,
            focus_ring,
            cx.focus_handle(),
            theme,
            |_, _, _| {},
            |_, _, _| {},
            Some(|_: &gpui::ClickEvent, _: &mut gpui::Window, _: &mut gpui::App| {}),
            [None, None],
            |_, _, _| {},
            None,
        );
        labeled(label, div().w(SIDE_ROW).child(row), muted)
    });
    div().flex().flex_col().gap(px(6.0)).children(drawn)
}

fn gallery_side_tab(
    id: String,
    title: &'static str,
    [selected, hovered, pressed, focus_ring]: [bool; 4],
    status: Option<Status>,
    theme: &Theme,
    cx: &mut Context<Gallery>,
) -> gpui::AnyElement {
    tab::render_side(
        id,
        title,
        selected,
        hovered,
        pressed,
        focus_ring,
        status.map(|status| (status, Motion::STILL)),
        cx.focus_handle(),
        theme,
        |_, _, _| {},
        |_, _, _| {},
        |_, _, _| {},
        None,
        None,
    )
    .into_any_element()
}

/// The "Tab" story's states, in the side bar's form.
fn side_tab_gallery(
    theme: &Theme,
    muted: Hsla,
    cx: &mut Context<Gallery>,
) -> impl IntoElement + use<> {
    // Selected, under the pointer, pressed and with keyboard focus.
    let running = Some(Status::Running { progress: 62.0 });
    let states = [
        ("at rest", "tests", [false, false, false, false], None),
        (
            "under the pointer",
            "tests",
            [false, true, false, false],
            None,
        ),
        ("pressed", "tests", [false, false, true, false], None),
        ("keyboard focus", "tests", [false, true, false, true], None),
        ("selected", "tests", [true, false, false, false], None),
        (
            "selected, under the pointer",
            "tests",
            [true, true, false, false],
            None,
        ),
        (
            "with a status",
            "tests",
            [false, false, false, false],
            running,
        ),
        (
            "a long title",
            "integration tests of the whole server",
            [false, false, false, false],
            running,
        ),
    ];
    let drawn = states.map(|(label, title, stands, status)| {
        let id = format!("gallery-side-tab-{label}");
        let tab = gallery_side_tab(id, title, stands, status, theme, cx);
        labeled(label, div().w(SIDE_ROW).child(tab), muted)
    });
    div().flex().flex_col().gap(px(6.0)).children(drawn)
}

/// `project/Organisms.dc.html`, "Bar, on the side", with the card's sessions and tabs.
fn side_bar_gallery(theme: &Theme, cx: &mut Context<Gallery>) -> impl IntoElement + use<> {
    let session = |name: &'static str, open, hovered, cx: &mut Context<Gallery>| {
        session_row::render(
            format!("gallery-side-bar-session-{name}"),
            name,
            open,
            hovered,
            false,
            false,
            cx.focus_handle(),
            theme,
            |_, _, _| {},
            |_, _, _| {},
            Some(|_: &gpui::ClickEvent, _: &mut gpui::Window, _: &mut gpui::App| {}),
            [None, None],
            |_, _, _| {},
            None,
        )
        .into_any_element()
    };
    let tabs = [
        ("shell", true, None),
        ("tests", false, Some(Status::Running { progress: 62.0 })),
        ("agent", false, Some(Status::Blocked { progress: 40.0 })),
        ("build", false, Some(Status::Done)),
        ("server", false, Some(Status::Error { progress: 80.0 })),
    ];
    let mut rows = vec![session("steg", true, false, cx)];
    for (title, selected, status) in tabs {
        let id = format!("gallery-side-bar-tab-{title}");
        let stands = [selected, false, false, false];
        rows.push(gallery_side_tab(id, title, stands, status, theme, cx));
    }
    rows.push(session("asdlc", false, false, cx));
    rows.push(session("homelab", false, true, cx));
    let button = |id: &'static str, kind, size| {
        icon_button::render(
            id,
            kind,
            size,
            icon_button::State::AtRest,
            theme,
            |_, _, _| {},
        )
        .into_any_element()
    };
    let buttons = vec![
        button(
            "gallery-side-bar-move",
            IconKind::BarOnTop,
            bar::SIDE_BUTTON,
        ),
        button(
            "gallery-side-bar-palette",
            IconKind::Command,
            bar::SIDE_BUTTON,
        ),
    ];
    let new_session = button(
        "gallery-side-bar-new",
        IconKind::Plus,
        bar::SIDE_NEW_SESSION,
    );
    // Outlined by its own ground, since the bar has no fill.
    div()
        .flex_none()
        .h(px(392.0))
        .bg(theme.surface_ground())
        .border_1()
        .border_color(theme.outline())
        .child(bar::side(
            buttons,
            new_session,
            bar::side_rows(rows),
            false,
            theme,
        ))
}

/// The side bar and its parts, side by side.
fn side_gallery(theme: &Theme, muted: Hsla, cx: &mut Context<Gallery>) -> impl IntoElement + use<> {
    let icons = [
        ("chevron right", IconKind::ChevronRight),
        ("bar on the side", IconKind::BarOnSide),
        ("bar on top", IconKind::BarOnTop),
    ];
    // At the size they are drawn, and larger to check their shapes.
    let icons = icons.map(|(label, kind)| {
        let sizes = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(icon::render(kind, px(16.0), theme.text_secondary()))
            .child(icon::render(kind, px(64.0), theme.text_secondary()));
        labeled(label, sizes, muted)
    });
    div()
        .flex()
        .gap(px(32.0))
        // The size the app gives the whole window.
        .text_size(UI_BODY.size)
        .child(side_bar_gallery(theme, cx))
        .child(session_row_gallery(theme, muted, cx))
        .child(side_tab_gallery(theme, muted, cx))
        .child(div().flex().flex_col().gap(px(12.0)).children(icons))
}

/// `project/Molecules.dc.html`, "Session chip": its states, and its size when short of room.
fn session_chip_gallery(
    theme: &Theme,
    muted: Hsla,
    cx: &mut Context<Gallery>,
) -> impl IntoElement + use<> {
    let states = [
        ("at rest", "homelab", false, false, px(78.0)),
        ("under the pointer", "homelab", true, false, px(78.0)),
        ("pressed", "homelab", true, true, px(78.0)),
        ("short of room", "ho", false, false, px(40.0)),
    ];
    let drawn = states.map(|(label, name, hovered, pressed, width)| {
        let chip = session_chip::render(
            format!("gallery-chip-{label}"),
            name,
            hovered,
            pressed,
            width,
            cx.focus_handle(),
            theme,
            |_, _, _| {},
        );
        let label = div().text_color(muted).child(label);
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(chip)
            .child(label)
    });
    div().flex().gap(px(24.0)).children(drawn)
}

/// The palette's icons, the swatches, its row in each state, and its input at rest and typed into. "Empty
/// result" and the whole box are in [`palette_gallery`].
fn palette_parts_gallery(theme: &Theme, muted: Hsla) -> impl IntoElement + use<> {
    let icons = [
        ("palette", IconKind::Command),
        ("search", IconKind::Search),
        ("pane", IconKind::Pane),
        ("restore", IconKind::Restore),
        ("chevron down", IconKind::ChevronDown),
    ];
    let icons = icons.map(|(label, kind)| {
        labeled(
            label,
            icon::render(kind, px(16.0), theme.text_secondary()),
            muted,
        )
    });
    let swatches = [
        ("violet", theme.ramp_1_violet()),
        ("pink", theme.ramp_2_pink()),
        ("orange", theme.ramp_4_orange()),
        ("blue", theme.session_blue()),
        ("green", theme.ramp_6_green()),
    ];
    let swatches = swatches.map(|(label, colour)| labeled(label, swatch::render(colour), muted));
    let rows = [
        ("at rest", palette_row::State::AtRest),
        ("selected", palette_row::State::Selected),
        ("pressed", palette_row::State::Pressed),
    ];
    let rows = rows.map(|(label, state)| {
        let row = gallery_palette_row(label, None, label, state, theme);
        div().w(px(300.0)).child(row)
    });
    let inputs = ["", "tests"].map(|typed| {
        let input = palette_input::render(None, typed, "Go to a session, tab or pane", theme);
        div().w(px(300.0)).child(input)
    });
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .children(icons)
        .children(swatches)
        .children(rows)
        .children(inputs)
}

fn gallery_palette_row(
    id: &'static str,
    status: Option<Status>,
    title: &'static str,
    state: palette_row::State,
    theme: &Theme,
) -> gpui::AnyElement {
    let kind = palette_row::Kind::Place {
        status: status.map(|status| (status, Motion::STILL)),
        place: "steg \u{b7} tests".into(),
        folder: "~/src/steg".into(),
    };
    palette_row::render(id, title, kind, state, theme, |_, _, _| {}).into_any_element()
}

/// `project/Organisms.dc.html`, "Command palette", over its scrim: with places, with actions, with
/// nothing that matches, asking (`project/States.dc.html`, card 05), and choosing a colour or a
/// theme (`project/App.dc.html`, `app.pal.step`).
fn palette_gallery(theme: &Theme) -> impl IntoElement + use<> {
    let input =
        |mark, typed| palette_input::render(mark, typed, "Go to a session, tab or pane", theme);
    let failed = Some(Status::Error { progress: 100.0 });
    let rows = vec![
        group_label::render("Needs you", theme).into_any_element(),
        gallery_palette_row(
            "gallery-palette-failed",
            failed,
            "deploy",
            palette_row::State::Selected,
            theme,
        )
        .into_any_element(),
        group_label::render("Recent", theme).into_any_element(),
        gallery_palette_row(
            "gallery-palette-recent",
            None,
            "zsh",
            palette_row::State::AtRest,
            theme,
        )
        .into_any_element(),
    ];
    let action = |title: &'static str, keys: Option<&'static str>, state| {
        let kind = palette_row::Kind::Action {
            keys: keys.map(Into::into),
            hint: "".into(),
        };
        palette_row::render(title, title, kind, state, theme, |_, _, _| {}).into_any_element()
    };
    let actions = vec![
        action("Tab: New", Some("\u{2318}T"), palette_row::State::Selected),
        action("Tab: Close", None, palette_row::State::AtRest),
    ];
    let hint = Some("Type > to run an action instead.".into());
    let nothing =
        vec![empty_result::render("Nothing matches \"zz\"", hint, theme).into_any_element()];
    let answer = |title: &'static str, is_safe, consequence: &'static str, state| {
        let kind = palette_row::Kind::Answer {
            is_safe,
            consequence: consequence.into(),
        };
        palette_row::render(title, title, kind, state, theme, |_, _, _| {}).into_any_element()
    };
    let answers = vec![
        answer("Keep it running", true, "", palette_row::State::Selected),
        answer(
            "Close anyway",
            false,
            "ends cargo test",
            palette_row::State::AtRest,
        ),
    ];
    let choice = |title: &'static str, swatch, note: &'static str, state| {
        let kind = palette_row::Kind::Choice {
            swatch,
            note: note.into(),
        };
        palette_row::render(title, title, kind, state, theme, |_, _, _| {}).into_any_element()
    };
    let at_rest = palette_row::State::AtRest;
    let colour = |title, colour, note, state| choice(title, Some(colour), note, state);
    let themes = vec![
        choice(
            "Follows macOS",
            None,
            "current",
            palette_row::State::Selected,
        ),
        choice("Dark", None, "", at_rest),
        choice("Light", None, "", at_rest),
    ];
    let colours = vec![
        colour("Violet", theme.ramp_1_violet(), "current", at_rest),
        colour(
            "Pink",
            theme.ramp_2_pink(),
            "",
            palette_row::State::Selected,
        ),
        colour("Orange", theme.ramp_4_orange(), "", at_rest),
        colour("Blue", theme.session_blue(), "", at_rest),
        colour("Green", theme.ramp_6_green(), "", at_rest),
    ];
    let set = ["Step 2 of 2", "\u{21b5} set", "esc cancel"].as_slice();
    let still_running = ["cargo test is still running", "\u{21b5} keep", "esc keep"].as_slice();
    let go_to = ["\u{21b5} go to", "> actions", "? help"].as_slice();
    let run = ["2 actions", "\u{21b5} run", "\u{232b} on > to go to"].as_slice();
    let window = size(px(560.0), px(420.0));
    let drawn = [
        (input(None, ""), rows, go_to),
        (input(Some(">".into()), "tab"), actions, run),
        (input(None, "zz"), nothing, go_to),
        (
            palette_input::render_step("Close tab: tests", "", theme),
            answers,
            still_running,
        ),
        (
            palette_input::render_step("Session: Set colour", "", theme),
            colours,
            set,
        ),
        (
            palette_input::render_step("Settings: Theme", "", theme),
            themes,
            set,
        ),
    ];
    let drawn = drawn.map(|(input, list, footer)| {
        let drawn = palette::render(
            input,
            list,
            &gpui::ScrollHandle::new(),
            footer.iter().copied().map(Into::into),
            window,
            theme,
            |_, _, _| {},
        );
        div()
            .relative()
            .w(window.width)
            .h(window.height)
            .child(drawn)
    });
    div().flex().gap(px(12.0)).children(drawn)
}

struct Gallery {
    theme: Theme,
    focus_handle: FocusHandle,
}

impl Gallery {
    fn new(window: &mut Window, cx: &mut Context<Self>, appearance: Appearance) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let theme = Theme::with_default_session(appearance);
        cx.set_global(Theme::with_default_session(theme.appearance()));
        Self {
            theme,
            focus_handle,
        }
    }

    /// `t` toggles the gallery's own appearance. Only a person looking at
    /// `just run-gallery` can press it; `just capture-gallery` instead launches the
    /// binary twice, once per `STEG_GALLERY_THEME` value, so the capture needs no
    /// synthetic keystroke (which would need its own, separate Accessibility
    /// permission grant this recipe does not take on).
    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "t" {
            self.theme = Theme::with_default_session(self.theme.appearance().toggled());
            cx.set_global(Theme::with_default_session(self.theme.appearance()));
            cx.notify();
        }
    }
}

impl Focusable for Gallery {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let border = theme.outline();
        let text = theme.text();
        let muted = theme.text_muted();

        let colours = div().flex().flex_wrap().gap(px(10.0)).children(
            colour_entries(theme)
                .into_iter()
                .map(|(name, colour)| colour_swatch(name, colour, text, border, true)),
        );

        let ramp = theme.ramp();
        let ramp_extended = theme.ramp_extended();
        let ramps = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(ramp_gradient(&ramp.stops, px(320.0), px(20.0), muted))
            .child(ramp_gradient(&ramp_extended, px(320.0), px(20.0), muted));

        let spacing = div().flex().items_end().gap(px(6.0)).children(
            SPACE
                .iter()
                .map(|step| div().w(px(16.0)).h(*step).bg(theme.ramp_1_violet())),
        );

        let corners = div().flex().gap(px(10.0)).children(
            [
                ("radius.surface", RADIUS_SURFACE),
                ("radius.track", RADIUS_TRACK),
                ("radius.inner", RADIUS_INNER),
                ("radius.round", RADIUS_ROUND),
            ]
            .into_iter()
            .map(|(name, radius)| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.0))
                    .child(
                        div()
                            .w(px(48.0))
                            .h(px(48.0))
                            .rounded(radius)
                            .bg(theme.ramp_2_pink()),
                    )
                    .child(div().text_size(px(10.0)).text_color(muted).child(name))
            }),
        );

        let type_sizes = div().flex().flex_col().gap(px(4.0)).children(
            [
                ("ui.small", UI_SMALL),
                ("palette.input", PALETTE_INPUT),
                ("ui.body", UI_BODY.size),
                ("ui.label", UI_LABEL.size),
            ]
            .into_iter()
            .map(|(name, size)| {
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(90.0))
                            .text_size(px(10.0))
                            .text_color(muted)
                            .child(name),
                    )
                    .child(div().text_size(size).text_color(text).child("Aa steg"))
            }),
        );

        let dark_terminal = foundations::steg_dark(theme.ramp_1_violet());
        let light_terminal = foundations::steg_light(theme.ramp_1_violet());
        let terminal_themes = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(terminal_theme_row(
                "steg dark",
                &dark_terminal,
                muted,
                border,
            ))
            .child(terminal_theme_row(
                "steg light",
                &light_terminal,
                muted,
                border,
            ));

        // Five columns, not one: this screen's own height is the binding constraint
        // on the gallery window (observed clamped well short of the room a single
        // column of this section's rows would need), and this section has spare width
        // to spend instead. Each column has its own fixed width, so a long value
        // wraps onto a second line within its column rather than running off the
        // window's edge (team lead's review of the first capture found exactly that,
        // with three unconstrained columns) - this makes it a layout invariant, not
        // something only re-checked by eye each time.
        let tabs = tab_gallery(theme, muted, cx);
        let chips = session_chip_gallery(theme, muted, cx);
        let pane_captions = pane_caption_gallery(theme, muted);
        let bar = bar_gallery(theme, cx);
        let side = side_gallery(theme, muted, cx);

        let other_values = other_named_values(theme);
        let column_size = other_values.len().div_ceil(5);
        let other_column_width = px(220.0);
        let other = div()
            .flex()
            .gap(px(16.0))
            .children(other_values.chunks(column_size).map(|rows| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .w(other_column_width)
                    .children(rows.iter().map(|(name, value)| {
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(10.0)).text_color(muted).child(*name))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(text)
                                    .child(value.clone()),
                            )
                    }))
            }));

        div()
            .id("gallery-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .p(px(24.0))
            .bg(theme.surface_ground())
            .text_color(text)
            .child(format!(
                "steg-ui gallery ({}; press t to switch)",
                if matches!(theme.appearance(), Appearance::Dark) {
                    "dark"
                } else {
                    "light"
                },
            ))
            // First, as the window is too short for all there is and does not scroll.
            .child(section("Side bar", muted, side))
            .child(section(
                "Name field",
                muted,
                name_field_gallery(theme, muted),
            ))
            .child(section("Colours", muted, colours))
            .child(section("Ramps", muted, ramps))
            .child(section("Spacing", muted, spacing))
            .child(section("Corners", muted, corners))
            .child(section("Type", muted, type_sizes))
            .child(section(
                "Terminal themes (dark, light)",
                muted,
                terminal_themes,
            ))
            .child(section("Other named values", muted, other))
            .child(section(
                "Icon button",
                muted,
                icon_button_gallery(theme, muted),
            ))
            .child(section("Tooltip", muted, tooltip_gallery(theme, muted)))
            .child(section("Button", muted, button_gallery(theme, muted)))
            .child(section("Tab", muted, tabs))
            .child(section("Session chip", muted, chips))
            .child(section("Pane caption", muted, pane_captions))
            .child(section(
                "Split handle",
                muted,
                split_handle_gallery(theme, muted),
            ))
            .child(section("Bar", muted, bar))
            .child(section(
                "Palette row and input",
                muted,
                palette_parts_gallery(theme, muted),
            ))
            .child(section("Command palette", muted, palette_gallery(theme)))
    }
}

fn main() {
    let appearance = appearance_from_env(std::env::var("STEG_GALLERY_THEME").ok().as_deref());
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = WindowBounds::centered(size(px(1240.0), px(1190.0)), cx);
        let result = cx.open_window(
            WindowOptions {
                window_bounds: Some(bounds),
                titlebar: Some(TitlebarOptions {
                    title: Some("steg-ui gallery".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| Gallery::new(window, cx, appearance)),
        );
        if let Err(error) = result {
            eprintln!("gallery: failed to open window: {error}");
            cx.quit();
            return;
        }
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_is_light() {
        assert_eq!(appearance_from_env(None), Appearance::Light);
    }

    #[test]
    fn dark_is_recognised_in_any_case() {
        assert_eq!(appearance_from_env(Some("dark")), Appearance::Dark);
        assert_eq!(appearance_from_env(Some("DARK")), Appearance::Dark);
        assert_eq!(appearance_from_env(Some("Dark")), Appearance::Dark);
    }

    #[test]
    fn light_is_explicit_too() {
        assert_eq!(appearance_from_env(Some("light")), Appearance::Light);
    }

    #[test]
    fn an_unrecognised_value_falls_back_to_light_rather_than_failing() {
        assert_eq!(appearance_from_env(Some("sepia")), Appearance::Light);
    }

    #[test]
    fn the_gallery_theme_carries_the_appearance_asked_for() {
        assert_eq!(
            Theme::with_default_session(Appearance::Dark).appearance(),
            Appearance::Dark
        );
        assert_eq!(
            Theme::with_default_session(Appearance::Light).appearance(),
            Appearance::Light
        );
    }
}
