//! An attached screen says the keyboard protocol is in force while the program that asked for
//! it is in front, and no longer (`press-shift-return-and-other-exact-keys` R9). A real server,
//! a real zsh with its prompt marks and a real `/bin/sh` without them, and a throwaway home.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see dispatch/main.rs's own comment"
)]

#[path = "support/mod.rs"]
mod support;
#[path = "support/zsh.rs"]
mod zsh;

use std::process::Command;

use serde_json::json;
use steg_sdk::Screen;
use zsh::{Client, Home, first_pane, with_zsh};

/// Says who it is, asks for level 1 once, and waits.
const PROGRAM: &str = r"echo $$ > $HOME/pid
echo end >> $HOME/pid
printf '\033[>1u'
exec sleep 600
";

/// Whether some row of the screen is `text` and nothing else, as a command's output is.
fn shows(screen: &Screen, text: &str) -> bool {
    screen.rows.iter().any(|row| {
        let line: String = row.iter().map(|run| run.text.as_str()).collect();
        line.trim_end() == text
    })
}

/// Runs a command, waits for what it printed, and says whether the protocol is in force then.
fn in_force_after_another_command(client: &mut Client, pane: &str, word: &str) -> bool {
    client.type_line(pane, &format!("/bin/echo {word}"));
    client
        .wait_for_screen(|screen| shows(screen, word))
        .disambiguate_keys
}

/// Starts the program in the shell of `pane`, and returns its process id once it has asked.
fn start_the_program(client: &mut Client, home: &Home, pane: &str) -> String {
    let _ = std::fs::remove_file(home.path.join("pid"));
    client.type_line(pane, "/bin/sh $HOME/program");
    client.wait_for_screen(|screen| screen.disambiguate_keys);
    home.wait_for("pid").trim().to_owned()
}

/// Stops the program, runs another command, brings the program back, and then kills it.
fn stop_and_kill_in(client: &mut Client, home: &Home, pane: &str) {
    client.attach(pane);

    let pid = start_the_program(client, home, pane);
    client.type_text(pane, "\u{1a}");
    client.wait_for_screen(|screen| !screen.disambiguate_keys);
    assert!(!in_force_after_another_command(
        client,
        pane,
        "while-stopped"
    ));
    client.type_line(pane, "fg");
    client.wait_for_screen(|screen| screen.disambiguate_keys);

    let killed = Command::new("/bin/kill").args(["-9", &pid]).status();
    assert!(killed.unwrap().success());
    client.wait_for_screen(|screen| !screen.disambiguate_keys);
    assert!(!in_force_after_another_command(client, pane, "after-kill"));
}

#[test]
fn in_zsh_a_stopped_program_has_the_protocol_again_and_a_killed_one_leaves_none() {
    let home = Home::new();
    home.write("program", PROGRAM);
    with_zsh(&home, |client, _| {
        let (_, pane) = first_pane(client);
        stop_and_kill_in(client, &home, &pane);
    });
}

#[test]
fn in_sh_without_prompt_marks_the_same_holds() {
    let home = Home::new();
    home.write("program", PROGRAM);
    with_zsh(&home, |client, _| {
        first_pane(client);
        let shell = json!({ "target": "1", "program": ["/bin/sh", "-i"] });
        let tab = client.call("tab.new", shell);
        let tab = format!("@{}", tab["id"].as_str().unwrap());
        let panes = client.call("pane.list", json!({ "target": tab }));
        let pane = format!("@{}", panes[0]["id"].as_str().unwrap());
        stop_and_kill_in(client, &home, &pane);
    });
}
