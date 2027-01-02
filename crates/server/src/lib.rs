//! Steg's server: the kernel plus its local socket.
//!
//! Starts on demand and outlives the app (R1-R5).
//!
//! TASK-1.40 lands this crate's first behaviour: running a pane's program
//! (`pane`, `pty`) and its environment (`env`). The kernel holds the
//! state (`steg_kernel::Tree::start_program`/`record_exit`/
//! `restart_program`); this crate is where that state meets real I/O
//! (doc-16 R1). TASK-1.75 adds `dispatch`, which routes a request to the
//! kernel and maps its errors.
//!
//! TASK-1.44 (part A) adds the socket, the one-server-per-socket
//! arbiter, and the handshake: `config`, `paths`, `bind`, `arbiter`,
//! `connection`, `listen`. [`serve`] runs in the foreground of whichever
//! process calls it, with no detaching - a server that starts on demand,
//! detaches, captures a login-shell environment, and stops itself after
//! an idle period is part B's, a separate task.

mod arbiter;
mod bind;
mod config;
mod connection;
mod detach;
mod dispatch;
mod env;
mod error;
mod fit;
mod front;
mod id_mark;
mod idle;
mod listen;
mod log;
mod login_env;
mod mac_env;
mod outbound;
mod pane;
mod paths;
mod process;
mod program_input;
mod program_param;
mod pty;
mod random;
mod runtime;
mod saved;
mod saver;
mod signal;
mod signals;
mod state_dir;
#[cfg(test)]
mod test_support;
mod themes;
mod zsh;

pub use arbiter::{Arbitration, Reason as ArbitrationReason, ServerHandle, attempt};
pub use config::{
    DEFAULT_ACCEPT_ERROR_BACKOFF, DEFAULT_ARBITRATION_TIMEOUT, DEFAULT_HANDSHAKE_TIMEOUT,
    DEFAULT_IDLE_TIMEOUT, ServerConfig,
};
pub use connection::ConnectionEvent;
pub use detach::detach;
pub use dispatch::{Context, Outcome, dispatch};
pub use env::pane_environment;
pub use error::Error;
pub use listen::{RecoverableAcceptError, ServeOutcome, Stopper, resolve_socket_path, run, serve};
pub use login_env::{Capture, FallbackReason, LoginIdentity, capture_login_environment};
pub use pane::{CopySlot, PaneEvent, PaneHandle, start};
pub use paths::Reason as PathReason;
pub use program_param::program_from_request;
pub use pty::{LaunchSpec, ProgramLauncher, RealLauncher, SpawnedProgram};
pub use runtime::{FORCE_GRACE_DEFAULT, LoginShell, Runtime, build_login_shell};
pub use signals::StopSignals;
