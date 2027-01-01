//! Molecules (doc-17): atoms built into one unit that does one job, holding no state
//! beyond the passing kind (hovered, pressed, open, being edited). Uses only atoms and
//! foundations (R119).
//!
//! `a-window-to-work-in` task 12's own first two: [`tab`] and [`pane_caption`].

pub mod empty_result;
pub mod name_field;
pub mod palette_input;
pub mod palette_row;
pub mod pane_caption;
pub mod session_chip;
pub mod session_row;
pub mod split_handle;
pub mod tab;
