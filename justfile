# The project's entrypoints. `just` lists them. Agents and people run these, never cargo directly,
# so the same thing runs by hand, in a task's worktree and in CI.
#
# Output is quiet: a step that passes prints one line. A step that fails prints the end of its
# output and the path of the full log. STEG_VERBOSE=1 shows everything.
#
# A heavy cargo step (build/test/clippy) takes one of a small number of machine-wide slots
# before it runs, so several `just check`/`just test` runs on this machine don't starve each
# other's timing-sensitive tests (TASK-1.132). STEG_CHECK_SLOTS sets how many (default 2; 0
# means no limit). STEG_CHECK_SLOT_WAIT_S bounds how long a waiter will wait before failing the
# step outright (default: unbounded) - see tools/src/steg_tools/quiet.py for the rest.
#
# Until the Rust workspace exists, each step says so and passes. Once Cargo.toml is there, a
# step does its real work or fails; none passes by doing nothing.

set shell := ["bash", "-euo", "pipefail", "-c"]

rust := if path_exists("Cargo.toml") == "true" { "yes" } else { "no" }

# The tools are a small Python package in tools/, run through uv.
quiet := "uv run --quiet --project tools steg-quiet"
affected := "uv run --quiet --project tools steg-affected"
check_affected := "uv run --quiet --project tools steg-check-affected"

# mise.toml pins the Zig toolchain ghostty-vt-sys's build needs (TASK-1.34). Resolved once
# here, never required: if mise isn't installed, or hasn't installed this pin yet, this is
# the empty string, not a failure - `just` evaluates every backtick on every invocation
# (even `just fmt` or `just deny`, which never touch Zig), so this must never error on a
# machine with no mise at all. A recipe that actually compiles the workspace exports `ZIG`
# from it, conditionally (see `lint`/`test`/`test-all`/`check-packages`/`build`/`run` below);
# every other recipe is unaffected. Left unset rather than exported empty on purpose: an
# empty `ZIG` is worse than an unset one - `ghostty-vt-sys`'s own build.rs checks `ZIG` first
# and would try to run it verbatim, where an unset `ZIG` falls through to that build.rs's own
# fallback chain (a bare `zig` on PATH, then its own `mise which zig`, then a panic that says
# exactly what to install).
zig := `mise which zig 2>/dev/null || true`

[private]
default:
    @just --list

# what a change must pass before it is called done: format, lint, boundaries, licences, the affected tests, every package alone, the tools' own tests, the architecture model, this file's own recipe names, the design's data file against the saved pages, steg-ui's levels and named values (doc-17 R119, R120, R121, R122, R123), and that the shipped app never carries GPUI's test-support feature (doc-16 R12)
check: _trim-cache check-fmt lint check-boundaries check-shipped-features check-foundations check-foundations-public-surface check-design deny test check-packages test-tools check-architecture check-recipes check-ui-levels check-ui-colours
    @echo "ok      check (full, $(git rev-parse HEAD))"

# Keeps `target/` from growing without end: past 20 GB it drops the incremental cache, and if
# that is not enough (old builds of changed dependencies pile up beside it) the whole debug
# build, which the next command then makes again. A profile (debug, release) whose `deps`
# folder holds a very large number of files goes too, whatever its size: a test's pane has that
# folder first on its PATH, and a zsh that reads 500,000 names there is too slow for its test.
# Runs before a build, never during one.
_trim-cache limit="20" files="100000":
    #!/usr/bin/env bash
    set -euo pipefail
    size() { if [ -d target ]; then du -sk target | awk '{print int($1 / 1048576)}'; else echo 0; fi; }
    for dir in target/debug/incremental target/debug; do
        before="$(size)"
        # Written this way round so a comparison that errors deletes nothing.
        [ "$before" -ge "{{limit}}" ] || break
        rm -rf "$dir"
        echo "ok      _trim-cache: target/ was ${before} GB, removed $dir"
    done
    for deps in target/*/deps; do
        [ -d "$deps" ] || continue
        # `ls -f` does not sort, so a huge folder is still counted quickly.
        count="$(ls -f "$deps" | wc -l | tr -d ' ')"
        [ "$count" -ge "{{files}}" ] || continue
        rm -rf "${deps%/deps}"
        echo "ok      _trim-cache: $deps held $count files, removed ${deps%/deps}"
    done

# Seeds Zig's own package cache (`ZIG_GLOBAL_CACHE_DIR`, .cargo/config.toml) from the
# committed, read-only tarballs in third_party/ghostty-vt-zig-deps/p/, so a real build never
# reaches the network for them (third_party/README.md). `target/` is already gitignored and
# cargo-owned, so it's where Zig's own cache - fetched packages under `p/`, its compiled
# artifacts under `b/`/`h/`/`o/` - lives too; pointing `ZIG_GLOBAL_CACHE_DIR` straight at the
# tracked vendor directory instead filled it with megabytes of Zig's build cache on the first
# real build (found while building this task). `cp -n` is a no-op once seeded once.
[private]
zig-deps-seeded:
    #!/usr/bin/env bash
    # Copies, not `cp -n`: BSD cp (macOS) exits 1 when `-n` skips an already-present
    # file, which is the common case here (every run after the first) - `cp -n ...
    # || true` would make a *genuine* failure (missing source, unwritable target/)
    # silent too. Checking each destination ourselves tells the two apart.
    set -euo pipefail
    mkdir -p target/zig-global-cache/p
    shopt -s nullglob
    tarballs=(third_party/ghostty-vt-zig-deps/p/*.tar.gz)
    if [ ${#tarballs[@]} -eq 0 ]; then
        echo "error   zig-deps-seeded: no tarballs found under third_party/ghostty-vt-zig-deps/p/ (third_party/README.md)" >&2
        exit 1
    fi
    for f in "${tarballs[@]}"; do
        dest="target/zig-global-cache/p/$(basename "$f")"
        [ -e "$dest" ] && continue
        if ! cp "$f" "$dest"; then
            echo "error   zig-deps-seeded: failed to copy $f to $dest - check third_party/ghostty-vt-zig-deps/p/ is present and target/ is writable (third_party/README.md)" >&2
            exit 1
        fi
    done

# the tests for the crates this change touches and the crates that depend on them
# (steg-affected chooses). `base` defaults to `origin/main`, steg-affected's own default, so
# a plain `just test` (what `check` itself calls) is unaffected; `check-affected` (R3) passes
# its own `base` through here too, so `test`'s own self-scoping reads the same diff
# check-affected's other fourteen steps do, not `origin/main` regardless (review finding on
# pull request 262 - see check-affected's own comment).
test base="origin/main": zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{rust}}" = no ]; then echo "skip    tests: no Rust workspace yet"; exit 0; fi
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    selection="$({{affected}} --base "{{base}}")"
    case "$selection" in
        none) echo "skip    tests: this change touches no crate" ;;
        all)  {{quiet}} "tests (every crate)" -- cargo test --workspace ;;
        *)    {{quiet}} "tests ($selection)" -- cargo test $selection ;;
    esac

# every test in the workspace, whatever changed
test-all: zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{rust}}" = no ]; then echo "skip    tests: no Rust workspace yet"; exit 0; fi
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    {{quiet}} "tests (every crate)" -- cargo test --workspace

# run one named test, or one test file, in one crate (`cargo test -p <package> <filter>`),
# the same invocation shape `test`/`check-packages` already use - so it takes a
# STEG_CHECK_SLOTS slot and the STEG_QUIET_TIMEOUT_S bound the way theirs do, with no new
# code: steg_tools.quiet's own _HEAVY_CARGO_SUBCOMMANDS already lists `cargo test`
test-one package filter: zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    {{quiet}} "test ({{package}}, {{filter}})" -- cargo test -p "{{package}}" "{{filter}}"

# the tests for the tools in tools/
test-tools:
    @{{quiet}} "tool tests" -- uv run --quiet --project tools pytest -q tools/tests

# build and test each package alone (`cargo -p`, no `--all-features`, deliberately - see below): part of
# `check`, because a `--workspace` build unifies an optional feature on for every member that shares the
# dependency, even one whose own Cargo.toml never asked for it (doc-16 R105, R110); building each package
# by itself is the only way to prove the kernel never ends up able to compile against the sdk's optional
# parts, whatever some other member turns on in the same `--workspace` run. Also, with ghostty-vt now a
# real dependency (TASK-1.34), this is the step that pays Zig's build cost for steg-kernel alone - seeded
# from the vendored tarballs first so it never reaches the network.
#
# steg-sdk alone is also tested a second time, with `--features local-socket` turned on just
# for it: neither this loop's own default (no features) nor `lint`'s `--all-features` runs a
# test, so without this second run the local-socket provider's own tests (TASK-1.70) would
# never execute under `just check` at all - proving the package both with the feature off
# (the default every other consumer gets) and on (what its own tests need), each alone.
#
# steg-server alone is tested a second time the same way, with `--features race-fixture` -
# the same reason: off by default (a review of TASK-1.44 found the race test's own fixture
# binary should not build for an ordinary `cargo build`), so without this second run the
# race test (AC #2) would never execute under `just check` either. A third run, with
# `--features pty-race-fixture` (TASK-1.112), is the same reason again for the
# cross-process pty-open race's own fixture and proof test.
#
# steg-server alone is tested a fourth time, with `--features accept-backoff-fixture`
# (TASK-1.98) - same reason again: without this run, the accept-loop backoff/stop/fatal
# tests (`tests/accept_backoff.rs`) would never execute under `just check`.
#
# steg alone, the same way again, with `--features fixtures` (TASK-1.77): off by default for
# the identical reason - its two fixture binaries (the process-group-leader and autostart
# -client cases) should not build for an ordinary `cargo build -p steg`, so without this run
# `server_start.rs` (AC #1-#6) would never execute under `just check` either.
#
# Each run with a fixture feature on names only the test files that need the feature. The rest
# of the suite has already run, without it, on the line above.
#
# `packages` defaults to all six, so a plain `just check-packages` (what `check` itself calls,
# and what a builder types) builds and tests exactly what it always has (R2, byte for byte) -
# `check-affected` (R3) is the only caller that ever passes a narrower list, space-separated,
# the same shape `selection()`'s own `-p a -p b` string becomes once the `-p` flags are
# stripped, so this one loop is shared rather than copied between the scoped and unscoped
# recipe, and the two can never drift apart.
check-packages packages="steg-sdk steg-kernel steg-server steg steg-ui steg-app": zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{rust}}" = no ]; then echo "skip    check-packages: no Rust workspace yet"; exit 0; fi
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    for pkg in {{packages}}; do
        {{quiet}} "build ($pkg)" -- cargo build -p "$pkg"
        {{quiet}} "test ($pkg)" -- cargo test -p "$pkg"
        if [ "$pkg" = steg-sdk ]; then
            {{quiet}} "test (steg-sdk, local-socket)" -- cargo test -p steg-sdk --features local-socket
        fi
        if [ "$pkg" = steg-server ]; then
            {{quiet}} "test (steg-server, race-fixture)" -- cargo test -p steg-server --features race-fixture --test race
            {{quiet}} "test (steg-server, pty-race-fixture)" -- cargo test -p steg-server --features pty-race-fixture --test openpty_race
            {{quiet}} "test (steg-server, accept-backoff-fixture)" -- cargo test -p steg-server --features accept-backoff-fixture --test accept_backoff
        fi
        if [ "$pkg" = steg ]; then
            {{quiet}} "test (steg, fixtures)" -- cargo test -p steg --features fixtures --test server_start --test login_environment --test idle_stop --test server_log_process --test cli_themes
        fi
    done

# runs TASK-1.112's own ignored negative control on demand - not part of `just check`: its
# pass/fail depends on what else this machine is doing with ptys at the moment it runs, not only
# on this crate's own code (`tests/openpty_race.rs`'s own module doc has why), so it is read for
# the record each time, as a comment on the task's pull request, rather than trusted to gate
# every run
test-openpty-race-control:
    @{{quiet}} "openpty race control" -- cargo test -p steg-server --features pty-race-fixture --test openpty_race -- --ignored --nocapture cross_process_opens_with_no_retry_the_permanent_control_eventually_fails

# runs `the-cursor-animates-by-default/07-differential-run-and-string-state-high-bytes`'s own
# larger randomised differential run on demand - not part of `just check`: the same shape of thing
# as `test-openpty-race-control` above (a test whose own thoroughness trades against every
# ordinary run's speed, kept as code and run on demand), its result recorded as a pull request
# comment rather than trusted to gate every run. Needs the pinned Zig (steg-kernel links
# ghostty-vt), unlike openpty_race.rs's own recipe above.
test-cursor-blink-differential-control: zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    {{quiet}} "cursor-blink randomised differential run (large)" -- cargo test -p steg-kernel --lib -- --ignored --nocapture randomised_differential_run_against_the_real_engine_large

# prints what 50,000 lines of history cost to read and to hold (`keep-more-scrollback` R12,
# R13 and C2), in release since the times are what a person waits. Not part of `just check`: it
# compares nothing. STEG_VERBOSE=1 shows what it prints.
test-scrollback-depth: zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    {{quiet}} "50,000 lines of history" -- cargo test -p steg-server --release --test kernel_scrollback_depth -- --ignored --nocapture

# format the code
fmt:
    @if [ "{{rust}}" = no ]; then echo "skip    format: no Rust workspace yet"; else {{quiet}} "format" -- cargo fmt --all; fi

# fail if the code is not formatted
check-fmt:
    @if [ "{{rust}}" = no ]; then echo "skip    format check: no Rust workspace yet"; else {{quiet}} "format check" -- cargo fmt --all --check; fi

# lints, with warnings as errors. --all-features so a feature-gated module (such as the sdk's
# local-socket provider, R103) is linted too, not silently skipped by every check that runs here.
# Seeded first (zig-deps-seeded): --all-features turns on steg-sdk's local-socket feature for
# everything in the --workspace build, which still links ghostty-vt through steg-kernel.
#
# `scope` defaults to `--workspace`, so a plain `just lint` (what `check` itself calls) lints
# exactly what it always has (R2, byte for byte); `check-affected` (R3) is the only caller
# that ever narrows it, to `selection()`'s own `-p a -p b` string - keeping `--all-features`
# even then, since R3 scopes which crates lint sees, not what it checks on them.
lint scope="--workspace": zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{rust}}" = no ]; then echo "skip    lint: no Rust workspace yet"; exit 0; fi
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    {{quiet}} "lint" -- cargo clippy {{scope}} --all-targets --all-features -- -D warnings

# refuse a dependency whose licence is not allowed (MIT project, nothing GPL or AGPL)
deny:
    @if [ "{{rust}}" = no ]; then echo "skip    licences: no Rust workspace yet"; else {{quiet}} "licences" -- cargo deny check licenses; fi

# refuse a crate dependency that crosses the boundaries in .claude/rules/architecture.md (boundaries.toml)
check-boundaries:
    @if [ "{{rust}}" = no ]; then echo "skip    boundaries: no Rust workspace yet"; else {{quiet}} "boundaries" -- uv run --quiet --project tools steg-boundaries; fi

# refuse any workspace member's own declared dependency edge, or [features] table entry, that carries GPUI's test-support feature anywhere but a [dev-dependencies] edge (doc-16 R12)
check-shipped-features:
    @if [ "{{rust}}" = no ]; then echo "skip    shipped features: no Rust workspace yet"; else {{quiet}} "shipped features" -- uv run --quiet --project tools steg-shipped-features; fi

# write crates/ui/src/foundations/generated.rs and crates/sdk/src/theme_builtin.rs from crates/ui/design/foundations.json (doc-17 R121), then format them - run this, then commit, whenever the data file changes
generate-foundations:
    @uv run --quiet --project tools steg-generate-foundations
    @cargo fmt -p steg-ui -- crates/ui/src/foundations/generated.rs
    @cargo fmt -p steg-sdk -- crates/sdk/src/theme_builtin.rs

# fail if generated.rs or theme_builtin.rs doesn't match foundations.json (doc-17 R121) - naming `just generate-foundations` as the fix
check-foundations:
    @if [ "{{rust}}" = no ]; then echo "skip    foundations: no Rust workspace yet"; else {{quiet}} "foundations" -- uv run --quiet --project tools steg-generate-foundations --check; fi

# fail if a pub fn anywhere in the steg-ui crate (not just foundations) is declared to return a bare Hsla outside impl Theme (doc-17 R123) - see the check's own docstring for exactly what it matches and its stated limits
check-foundations-public-surface:
    @if [ "{{rust}}" = no ]; then echo "skip    foundations public surface: no Rust workspace yet"; else {{quiet}} "foundations public surface" -- uv run --quiet --project tools steg-foundations-public-surface; fi

# check crates/ui/design/foundations.json against the saved foundations pages' rendered
# markup, by name and value (doc-17, R121, R122; TASK-1.96) - not gated on `rust`: the
# data file and the saved pages are committed regardless of whether the Rust workspace
# exists yet
check-design:
    @{{quiet}} "design pages" -- uv run --quiet --project tools steg-design-check

# install or check what the recipes need beyond Rust itself (cargo-deny first, then the
# pinned Zig mise.toml names - idempotent, and a no-op once it's installed)
setup:
    #!/usr/bin/env bash
    set -euo pipefail
    if command -v cargo-deny >/dev/null 2>&1; then
        echo "ok      cargo-deny already installed"
    else
        {{quiet}} "install cargo-deny" -- cargo install cargo-deny --locked
    fi
    if command -v mise >/dev/null 2>&1; then
        {{quiet}} "install the pinned Zig (mise.toml)" -- mise install
    else
        echo "skip    mise install: mise isn't on PATH - install it to build ghostty-vt (third_party/README.md)"
    fi

# build everything
build: zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{rust}}" = no ]; then echo "skip    build: no Rust workspace yet"; exit 0; fi
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    {{quiet}} "build" -- cargo build --workspace

# assemble target/release/steg-app.app (steg-app and steg side by side in Contents/MacOS/, a
# minimal Info.plist) and copy it to `dest` as steg.app - `dest` defaults to ~/Applications,
# the folder Spotlight indexes (made first with mkdir -p if it doesn't exist yet); override it
# (`just build-app <path>`) to assemble into a throwaway directory instead, such as when
# proving the recipe without touching the real ~/Applications. No icon (doc-10 puts one out of
# scope) and no signing (R1's own Q2, answered: built locally, unsigned, for this machine
# only) - `resolve_binary` (crates/app/src/startup.rs) already finds `steg` beside its own
# binary with no new environment variable once the two sit side by side here.
build-app dest=(env_var('HOME') + "/Applications"): _trim-cache zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{rust}}" = no ]; then echo "skip    build-app: no Rust workspace yet"; exit 0; fi
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    {{quiet}} "build (release, steg-app + steg)" -- cargo build --release -p steg-app -p steg
    bundle="target/release/steg-app.app"
    rm -rf "$bundle"
    mkdir -p "$bundle/Contents/MacOS"
    cp target/release/steg-app target/release/steg "$bundle/Contents/MacOS/"
    cat > "$bundle/Contents/Info.plist" <<PLIST
    <?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
    <plist version="1.0">
    <dict>
        <key>CFBundleExecutable</key>
        <string>steg-app</string>
        <key>CFBundleIdentifier</key>
        <string>io.bruk.steg</string>
        <key>CFBundleName</key>
        <string>steg</string>
    </dict>
    </plist>
    PLIST
    mkdir -p "{{dest}}"
    rm -rf "{{dest}}/steg.app"
    cp -R "$bundle" "{{dest}}/steg.app"
    echo "ok      build-app: {{dest}}/steg.app"

# run the app - builds the steg binary the app autostarts from resolve_binary()
run: zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{rust}}" = no ]; then echo "skip    run: no Rust workspace yet"; exit 0; fi
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    cargo build --package steg
    cargo run --package steg-app

# open the gallery for a person to look at (doc-17 R124); STEG_GALLERY_THEME=dark opens it
# in the other state, `t` toggles live - drawn entirely from foundations (TASK-1.93)
run-gallery: zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{rust}}" = no ]; then echo "skip    run-gallery: no Rust workspace yet"; exit 0; fi
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    cargo run --package steg-ui --bin gallery

# capture the gallery to target/gallery/{light,dark}.png with no person at the screen
# (TASK-1.91's plan, doc-17 R124/AC#3) - both states, so the pull request can carry both.
# Needs the invoking terminal to already hold a one-time, interactive Screen Recording
# permission grant (crates/ui/CLAUDE.md); fails outright, naming that permission, rather
# than attach a blank or wrong image, since `screencapture` exits 0 either way. Never part
# of `just check`: the gallery stays on OS-level screen capture by design - it shows every
# component in every state, not a running session - and GitHub's hosted macOS runner
# cannot grant the Screen Recording permission that needs anyway (crates/ui/CLAUDE.md) -
# `just check` only ever compiles the gallery, never runs it.
capture-gallery: zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{rust}}" = no ]; then echo "skip    capture-gallery: no Rust workspace yet"; exit 0; fi
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    {{quiet}} "build (gallery)" -- cargo build -p steg-ui --bin gallery
    mkdir -p target/gallery
    pids=()
    # Ends every gallery process this recipe starts, on every path - a failed capture or a
    # failed check must not leave a window running.
    trap 'for pid in "${pids[@]:-}"; do [ -n "${pid:-}" ] && kill "$pid" 2>/dev/null; done; wait 2>/dev/null || true' EXIT

    capture_one() {
        local theme="$1" r="$2" g="$3" b="$4"
        STEG_GALLERY_THEME="$theme" ./target/debug/gallery &
        local pid=$!
        pids+=("$pid")
        local window_id=""
        for _ in $(seq 1 40); do
            # `|| window_id=""`: a lookup attempt that fails (the window isn't on screen
            # yet) must be retried, not abort the recipe - under `set -e`, an unguarded
            # `var="$(pipeline)"` assignment is a plain top-level command, so a non-zero
            # pipeline exit (pipefail) would exit the whole script right here, skipping
            # every remaining attempt and this function's own "never opened" message.
            window_id="$(swift crates/ui/gallery/window_id.swift "$pid" 2>/dev/null | head -1 | cut -d' ' -f1)" || window_id=""
            [ -n "$window_id" ] && break
            sleep 0.25
        done
        if [ -z "$window_id" ]; then
            echo "error   capture-gallery ($theme): the gallery never opened a window within 10s" >&2
            return 1
        fi
        /usr/sbin/screencapture -x -o -l "$window_id" "target/gallery/$theme.png"
        {{quiet}} "gallery image ($theme)" -- uv run --quiet --project tools steg-gallery-check "target/gallery/$theme.png" 8 60 "$r" "$g" "$b"
    }

    # (8, 60): x=8 stays inside the gallery's own root padding (24px) for any row, so
    # nothing ever draws content there; y=60 clears the OS-drawn titlebar the captured
    # window image includes above GPUI's own content, which y=8 did not (observed
    # while building this task - it landed inside the titlebar chrome instead).
    # Checked against surface.ground's own resolved hex for each appearance
    # (crates/ui/design/foundations.json), not a swatch: a swatch's own position would
    # move with any layout change, this corner never does.
    capture_one light 241 239 236
    capture_one dark 14 13 16

# write stills and (for a scenario with motion) a recording of the app's own running
# terminal view to target/scenarios/<name>/, with no window shown on screen, no input
# injected into the operating system, no screen capture and no clipboard use (this intent's
# own spec, R1) - builds `steg` first and points STEG_BINARY at it, since the example's own
# binary directory (target/<profile>/examples/) never holds `steg` beside it the way
# `resolve_binary`'s other fallback assumes (`crates/app/src/startup.rs`). This recipe
# starts this run's own throwaway server itself, on a fresh socket of its own, the same
# shape `capture-gallery` already uses for its own background process (a `trap` that ends
# it on every exit path) - `crates/app/examples/capture_scenario/main.rs`'s own module doc
# explains why the server is started here rather than autostarted by the example (found
# while building this task: the sdk's own autostart was unreliable called from that
# example's own process on this machine). Never part of `just check` - the same reason
# `capture-gallery` isn't: `check`'s own `lint` step already compiles and lints the
# example, not that it runs correctly.
#
# Runs the already-built example binary directly as this recipe's own child, never through
# `cargo run` (a re-review finding on this task's own pull request): `cargo run` spawns the
# compiled binary as *its own* child, so a signal reaching only `cargo run`'s pid - which is
# all the previous shape of this recipe's `scenario_pid` ever was - never reaches the binary
# underneath it, orphaning it; `{{quiet}}`'s own Python wrapper has the identical problem one
# layer further up for the same reason (it spawns its own command in a fresh session so it
# can `killpg` on its *own* timeout, which equally means `scenario_pid` was never this
# wrapper's real child either way). `cargo build --message-format=json-render-diagnostics`
# below reports the built binary's own path directly, rather than guessing the usual
# `target/<profile>/examples/<name>` shape by convention (`capture-gallery`'s own
# `./target/debug/gallery` does guess that shape, for its own differently-named binary target
# - this recipe does not repeat that here, on request).
#
# A scenario that gives a `zshrc` draws a real shell, so it gets a server whose home is a
# folder inside this run's own socket directory, holding only that `.zshrc`
# (`crates/server/examples/zsh_server.rs`), never `steg server start`, whose home is the
# person's. The example itself refuses to start a shell in any other home.
capture-scenario name: zig-deps-seeded
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{rust}}" = no ]; then echo "skip    capture-scenario: no Rust workspace yet"; exit 0; fi
    if [ -n "{{zig}}" ]; then export ZIG="{{zig}}"; fi
    {{quiet}} "build (steg)" -- cargo build -p steg
    export STEG_BINARY="$(pwd)/target/debug/steg"
    mkdir -p .quiet
    # Removed first, not merely overwritten: `STEG_VERBOSE=1` (CLAUDE.md's own supported
    # mode) sends `{{quiet}}` down `run_live` instead, which never writes this log at all -
    # without this, a verbose run would silently grep a *stale* log a previous, quiet run
    # left behind, rather than failing with the message right below.
    rm -f .quiet/build-capture-scenario.log
    {{quiet}} "build (capture_scenario)" -- cargo build --example capture_scenario -p steg-app --message-format=json-render-diagnostics
    # `|| true`: under `set -e -o pipefail`, a `var=$(pipeline)` that finds nothing is still
    # a failing simple command - without this, the script would die right here, silently,
    # never reaching the explicit, readable error just below.
    scenario_binary="$(grep '"reason":"compiler-artifact"' .quiet/build-capture-scenario.log 2>/dev/null | grep '"name":"capture_scenario"' | grep -o '"executable":"[^"]*"' | tail -1 | cut -d'"' -f4)" || true
    if [ -z "$scenario_binary" ] || [ ! -x "$scenario_binary" ]; then
        echo "error   capture-scenario: could not find capture_scenario's own built executable path in .quiet/build-capture-scenario.log" >&2
        exit 1
    fi
    sock_dir="$(mktemp -d)"
    export STEG_SERVER="$sock_dir/s.sock"
    # Nothing a capture's server saves lands in the person's own state folder.
    export XDG_STATE_HOME="$sock_dir/state"
    zsh_home="$sock_dir/home"
    run_log=".quiet/capture-scenario-{{name}}.log"
    # Ends this run's own server, removes its socket directory, and reaches the scenario
    # process itself if it is still running - on every exit path (a failed capture, a failed
    # check inside the example, or this script itself being killed), never only the happy
    # path. `scenario_pid`, below, is `$scenario_binary`'s own pid directly (no `cargo run`,
    # no `{{quiet}}`, nothing between this script and it), so a plain `kill` here reaches the
    # real process, not a wrapper several layers above it that was never going to forward
    # anything down. `kill`'s own default signal (TERM) is given a bounded two seconds to let
    # the example unwind its own panic and tear down gpui cleanly; a process that is still
    # there after that is killed outright (`-KILL`) rather than left running - this is the
    # one case this recipe prefers over the example's own bounded waits getting a chance to
    # finish first, since a script being torn down is no longer waiting for anything.
    cleanup() {
        if [ -n "${scenario_pid:-}" ] && kill -0 "$scenario_pid" 2>/dev/null; then
            kill -TERM "$scenario_pid" 2>/dev/null || true
            for _ in $(seq 1 20); do
                kill -0 "$scenario_pid" 2>/dev/null || break
                sleep 0.1
            done
            if kill -0 "$scenario_pid" 2>/dev/null; then
                kill -KILL "$scenario_pid" 2>/dev/null || true
            fi
        fi
        "$STEG_BINARY" server stop --force --no-autostart >/dev/null 2>&1 || true
        rm -rf "$sock_dir"
    }
    trap cleanup EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    # Writes the `.zshrc`, and so makes the home, only for a scenario that gives one.
    "$scenario_binary" "{{name}}" "$zsh_home" --write-zshrc
    # What the window would start a server with if this run's own one went away.
    window_steg="$STEG_BINARY"
    if [ -e "$zsh_home/.zshrc" ]; then
        # Never an ordinary server: the window would then open the person's own shell in it.
        window_steg=/usr/bin/false
        rm -f .quiet/build-zsh-server.log
        {{quiet}} "build (zsh_server)" -- cargo build --example zsh_server -p steg-server --message-format=json-render-diagnostics
        zsh_server="$(grep '"reason":"compiler-artifact"' .quiet/build-zsh-server.log 2>/dev/null | grep '"name":"zsh_server"' | grep -o '"executable":"[^"]*"' | tail -1 | cut -d'"' -f4)" || true
        if [ -z "$zsh_server" ] || [ ! -x "$zsh_server" ]; then
            echo "error   capture-scenario: could not find zsh_server's own built executable path in .quiet/build-zsh-server.log" >&2
            exit 1
        fi
        "$zsh_server" "$STEG_SERVER" "$zsh_home" < /dev/null > /dev/null 2>&1 &
    else
        "$STEG_BINARY" server start --on-demand < /dev/null > /dev/null 2>&1 &
    fi
    started=0
    for _ in $(seq 1 100); do
        if "$STEG_BINARY" server show --no-autostart >/dev/null 2>&1; then
            started=1
            break
        fi
        sleep 0.1
    done
    if [ "$started" -ne 1 ]; then
        echo "error   capture-scenario: this run's own throwaway server never started within 10s" >&2
        exit 1
    fi
    # A settle margin, not part of the scripted timeline's own bounded wait (R6 - that
    # mechanism is `wait.rs`'s own, inside the example): found while building this task,
    # against the real server, that a server which has only just started answering its very
    # first probe can still be settling for a short real interval afterwards (a resize still
    # catching up), which the scripted timeline's own first key then races against. This is
    # the recipe giving a freshly-started process of its own a moment to settle before
    # anything depends on it, the same kind of margin `capture-gallery`'s own window-polling
    # loop already takes between attempts.
    sleep 0.5
    started_at="$(date +%s)"
    STEG_BINARY="$window_steg" "$scenario_binary" "{{name}}" "$zsh_home" > "$run_log" 2>&1 &
    scenario_pid=$!
    if wait "$scenario_pid"; then
        status=0
    else
        status=$?
    fi
    elapsed=$(( $(date +%s) - started_at ))
    if [ "$status" -eq 0 ]; then
        echo "ok      capture-scenario ({{name}}) (${elapsed}s)"
    else
        tail -n 60 "$run_log"
        echo "FAILED  capture-scenario ({{name}}) (exit $status, ${elapsed}s)"
        echo "full output: $run_log"
        exit "$status"
    fi

# which crates this change affects: all, none, or the -p flags `just test` passes to cargo
show-affected:
    @{{affected}}

# `check`'s own fifteen steps, each narrowed to what this change can affect (R3) - for work
# in progress, never the merge gate, whatever it prints: no scoped recipe ever prints the
# banner `check`'s own recipe body prints once every one of its prerequisites has actually
# passed (R9), so a scoped pass can never be pasted as that evidence by mistake. Reads
# steg-check-affected's three lines (CRATES/UI/ARCHITECTURE) with `eval`, the same division
# of labour `test` already has between `{{affected}}`'s print and its own `case`.
#
# `base` defaults to `origin/main`, `steg-check-affected`'s (and `steg-affected`'s) own
# default - overridable for the same reason `steg-affected --base` already is: to point the
# diff at a commit other than `origin/main` (this pull request's own demonstrations, made
# before this task merges, pass this explicitly). A wrong or stale `base` makes every one of
# these fifteen steps under-select, not over-select: `workspace.git`'s own `merge-base` call
# fails silently on an invalid ref (returns no files, not an error), so a typo here reads as
# "nothing changed" rather than refusing to run - another reason this recipe is never gate
# evidence. `test` (below) takes the same `base`, passed through, so its own self-scoping
# reads the same diff the other fourteen steps do instead of always diffing against the real
# `origin/main` regardless of this parameter - the gap a reviewer found the first time this
# recipe ran pre-merge (every demonstration's `test` step read this still-unmerged branch's
# own global files from the real `origin/main`, however narrow the demonstration's own diff
# was).
check-affected base="origin/main":
    #!/usr/bin/env bash
    set -euo pipefail
    commit="$(git rev-parse HEAD)"
    echo "scoped check — $commit — not gate evidence"
    just _trim-cache
    scope="$({{check_affected}} --base "{{base}}")"
    eval "$scope"

    just check-fmt

    case "$CRATES" in
        none) echo "skip    lint: this change touches no crate" ;;
        all)  just lint ;;
        *)    just lint "$CRATES" ;;
    esac

    if [ "$CRATES" = all ]; then
        just check-boundaries
        just check-shipped-features
    else
        echo "skip    check-boundaries: this change touches nothing global"
        echo "skip    check-shipped-features: this change touches nothing global"
    fi

    if [ "$UI" = yes ]; then
        just check-foundations
        just check-foundations-public-surface
        just check-design
    else
        echo "skip    check-foundations: this change touches no crates/ui/"
        echo "skip    check-foundations-public-surface: this change touches no crates/ui/"
        echo "skip    check-design: this change touches no crates/ui/"
    fi

    just deny
    just test "{{base}}"

    case "$CRATES" in
        none) echo "skip    check-packages: this change touches no crate" ;;
        all)  just check-packages ;;
        *)    just check-packages "${CRATES//-p /}" ;;
    esac

    if [ "$CRATES" = all ]; then
        just test-tools
    else
        echo "skip    test-tools: this change touches nothing global"
    fi

    if [ "$ARCHITECTURE" = yes ]; then
        just check-architecture
    else
        echo "skip    check-architecture: this change touches no architecture/"
    fi

    if [ "$CRATES" = all ]; then
        just check-recipes
    else
        echo "skip    check-recipes: this change touches nothing global"
    fi

    if [ "$UI" = yes ]; then
        just check-ui-levels
        just check-ui-colours
    else
        echo "skip    check-ui-levels: this change touches no crates/ui/"
        echo "skip    check-ui-colours: this change touches no crates/ui/"
    fi

# the architecture model (architecture/) validates against the LikeC4 grammar (doc-16, R108)
check-architecture:
    @{{quiet}} "architecture" -- npx --yes likec4@1.61.0 validate architecture

# a recipe's name starts with a verb on the list kept in tools/src/steg_tools/recipes.py (.claude/rules/just-recipes.md)
check-recipes:
    @{{quiet}} "recipe names" -- uv run --quiet --project tools steg-recipes

# refuse an import inside crates/ui/src that reaches from one of the four levels into a level that comes after it (doc-17 R119)
check-ui-levels:
    @{{quiet}} "ui levels" -- uv run --quiet --project tools steg-ui-levels

# refuse a colour literal inside crates/ui outside foundations (doc-17 R120)
check-ui-colours:
    @{{quiet}} "ui colours" -- uv run --quiet --project tools steg-ui-colours
