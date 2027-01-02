//! Steg.app: a GPUI window with one terminal (TASK-1.117's bare, read-only window; typing,
//! resizing and the IME, TASK-1.121; the latency budget, TASK-1.122). A client of the
//! server like any other, through the sdk and the public API, with no private channel.
//!
//! `AppWindow`, [`run`] and `clock` are the one surface an example target reaches - the same
//! surface `main.rs` itself already calls, not a wider one opened for the tool's own sake
//! (R11, this intent's own spec). `main.rs` is a thin wrapper, `fn main() { steg_app::run();
//! }`. `application.rs` holds the app around its window and `window.rs` the window; this file only names the modules and re-exports
//! exactly what `main.rs` and an example need (`.claude/rules/rust.md`: "`lib.rs` and
//! `mod.rs` hold `mod` and `pub use` lines only"). `AppWindow` itself carries one later,
//! disclosed exception to "not a wider one" - `window.rs`'s own doc on
//! `AppWindow::last_applied_seq` says why. [`TitleBarAction`] is what `AppWindow::new`'s own
//! argument is told, and [`Accessibility`] is where it reads two of macOS's settings.

mod accessibility;
mod actions;
mod application;
mod bar_setting;
mod caption;
mod client;
mod clipboard_setting;
pub mod clock;
mod closing;
mod divider;
mod empty;
mod ended;
mod find;
mod font_setting;
mod ime;
mod input_method;
mod keys;
mod last_session;
mod layout;
mod metrics;
mod model;
mod mouse;
mod option_key;
mod palette;
mod pointer;
mod reach;
mod rename;
mod scrollback;
mod scrollback_setting;
mod scrolls;
mod selection;
mod sessions;
mod side_bar;
mod size;
mod smallest_window;
mod startup;
mod status_motion;
mod strip;
mod tabs;
mod terminal_element;
mod theme_colours;
mod theme_setting;
mod tooltip;
mod traffic_lights;
mod window;

pub use accessibility::Accessibility;
pub use application::run;
pub use startup::Opening;
pub use strip::TitleBarAction;
pub use window::AppWindow;
