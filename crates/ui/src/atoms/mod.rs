//! Atoms (doc-17): one thing, built from no other component of this crate, with no say in
//! where it is placed. Uses only foundations (R119).
//!
//! `a-window-to-work-in` task 12's own first atoms, added for its two molecules
//! ([`crate::molecules::pane_caption`], [`crate::molecules::tab`]): [`icon`] (doc-10's
//! `DesignSystem.Atoms` row: "The icons") and [`status`] (same row: "the status ring and
//! bar in every state").

pub mod button;
pub mod fill;
pub mod group_label;
pub mod icon;
pub mod icon_button;
pub mod key_cap;
pub mod outline;
pub mod status;
pub mod swatch;
pub mod tooltip;
