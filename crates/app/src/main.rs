//! Steg.app's own binary entry point - a thin wrapper over `steg_app::run()`
//! (`lib.rs`'s own module doc), so an example target can reach the same window-opening
//! machinery through the crate's one public surface instead (R11, this intent's own spec).

fn main() {
    steg_app::run();
}
