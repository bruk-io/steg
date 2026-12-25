---
kind: task
step: 1
delivers: [R3, R4, R5, R9, R11, R12, R13]
size: 3
---
# Task: The API reference page, the recipe that writes it and the test that holds it

## What to build

Step 1 of `intent/read-reference-docs-for-the-cli-and-api/plan.md`; the requirements are in its `spec.md`.

- New `crates/steg/src/reference.rs`, public from `crates/steg/src/lib.rs`. `render()` takes nothing and returns a list of (file name, text) pairs, so later pages can be added. It reads only `steg_sdk::description()` and `steg_sdk::settings()`: no `std::env`, file, clock or process.
- `api.md` has, in the description's order:
  - a header saying it is generated, naming `just generate-reference` and the API version, with no date or commit hash;
  - every method: dotted name, summary, details, each parameter (name, kind, required, choices, summary, and the off summary of a switch), the reply with each field (a `Nested` reply by name and summary), what follows it, its error codes and `since`;
  - every event with every field;
  - every error code with its summary and exit status;
  - every setting: name, values, default, summary.
- New `crates/steg/examples/generate_reference.rs` writes each pair under `docs/reference/`, found from `env!("CARGO_MANIFEST_DIR")`. It deletes nothing and starts and contacts no server.
- `justfile`: recipe `generate-reference: zig-deps-seeded`, exporting `ZIG` as `lint` does, running `cargo run -p steg --example generate_reference` through `{{quiet}}`.
- New `crates/steg/tests/reference.rs`: renders, compares with the committed files, and fails on a difference or a missing file with "run `just generate-reference`" and the first differing line. It also walks the description itself and looks for each name under its method's or event's heading, and asserts no page holds the runner's `HOME` value, `/Users/` or `/home/`. `check-packages`, part of `just check`, runs it.
- Reword text that describes what is not built: the plugin sentence in `api.call`'s details (`crates/sdk/src/description/methods/api.rs`) and "a plugin" in the `client` noun's line (`methods/nouns.rs`). Read the generated page for any other such sentence.
- `docs/README.md` gains a line for `reference/`.
- Commit `docs/reference/api.md`.

## Done when

- `docs/reference/api.md` is committed with the header and holds every method, event, error code and setting with the details listed above.
- `just generate-reference` on a clean checkout with no server running leaves `git status` clean, and restores a deleted page while changing nothing else.
- `crates/steg/tests/reference.rs` passes, and its own walk of the description would fail if the renderer skipped a name.
- The pull request shows `just check` failing, naming `just generate-reference`, after a summary is changed, after a hand edit of the page and after the page is deleted.
- Neither the page nor the description text it prints speaks of plugins or anything else the build does not have.
- `just check` passes.
