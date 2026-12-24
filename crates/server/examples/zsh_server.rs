//! A real server whose login shell is `/bin/zsh` with a throwaway home, for a capture scenario
//! that gives a `zshrc` (`just capture-scenario`). `steg server start` cannot stand in for it:
//! that one always takes the home, and so the start-up files, of the person running it.
//!
//! Usage: `zsh_server <socket> <home>`. Both are required, so that a forgotten one can never
//! fall back to a real socket or a real home.

use std::path::PathBuf;

use steg_server::{LoginShell, ServeOutcome, ServerConfig, Stopper, serve};

/// Fixed, never this process's own: nothing of the person's environment reaches a pane.
const PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

fn main() {
    let mut args = std::env::args_os().skip(1);
    let (Some(socket), Some(home), None) = (args.next(), args.next(), args.next()) else {
        panic!("usage: zsh_server <socket> <home>");
    };
    let home = PathBuf::from(home)
        .canonicalize()
        .expect("the throwaway home should exist")
        .into_os_string()
        .into_string()
        .expect("the throwaway home's path should be UTF-8");

    let config = ServerConfig {
        socket_path: Some(PathBuf::from(socket)),
        login: LoginShell {
            argv0: "/bin/zsh".to_owned(),
            home: home.clone(),
            user: None,
            base_env: vec![("PATH".into(), PATH.into()), ("HOME".into(), home.into())],
        },
        // As `steg server start --on-demand` has, so that a run killed outright leaves nothing.
        idle_timeout: Some(steg_server::DEFAULT_IDLE_TIMEOUT),
        ..ServerConfig::default()
    };
    match serve(&config, &Stopper::new(), None) {
        Ok(ServeOutcome::Became) => {}
        Ok(ServeOutcome::AlreadyRunning) => panic!("a server is already on this socket"),
        Ok(ServeOutcome::Refuse(reason)) => panic!("could not start: {reason}"),
        Err(error) => panic!("could not start: {error}"),
    }
}
