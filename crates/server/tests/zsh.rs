//! In a stock zsh with nothing set up, a command a person types shows as running, then finished
//! or failed, and the person's own configuration loads as if steg were not there
//! (`intent/a-window-to-work-in/spec.md` R24, R25). A real server and a real `/bin/zsh`, with a
//! throwaway home: no file of the person running this is read.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see dispatch/main.rs's own comment"
)]

#[path = "support/mod.rs"]
mod support;
#[path = "support/zsh.rs"]
mod zsh;

use std::path::Path;

use serde_json::{Value, json};
use steg_sdk::Status;
use zsh::{Home, first_pane, steg_folder, with_zsh, with_zsh_from};

const RUNNING: Option<Status> = Some(Status::Running);
const FINISHED: Option<Status> = Some(Status::Finished);

const fn failed(exit_code: i32) -> Option<Status> {
    Some(Status::Failed { exit_code })
}

/// Every status event of a few typed commands, in a zsh with this `.zshrc`.
fn typed_commands_show_their_status(zshrc: &str) {
    let home = Home::new();
    home.write(".zshrc", zshrc);
    with_zsh(&home, |client, _| {
        let (_, pane) = first_pane(client);

        client.type_line(&pane, "cat");
        assert_eq!(client.next_status(), RUNNING);
        client.type_text(&pane, "\u{4}");
        assert_eq!(client.next_status(), FINISHED);

        // What is typed ends the last command's status before the line does anything (R83).
        client.type_line(&pane, "(exit 7)");
        assert_eq!(client.next_status(), None);
        assert_eq!(client.next_status(), RUNNING);
        assert_eq!(client.next_status(), failed(7));
        // So does an empty line, which does nothing else: the next event is the next line's.
        client.type_line(&pane, "");
        assert_eq!(client.next_status(), None);
        client.type_line(&pane, "true");
        assert_eq!(client.next_status(), RUNNING);
        assert_eq!(client.next_status(), FINISHED);
    });
}

#[test]
fn typed_commands_show_running_then_finished_or_failed() {
    typed_commands_show_their_status("");
}

#[test]
fn a_configuration_with_ksharrays_and_nounset_changes_no_status() {
    typed_commands_show_their_status("setopt ksharrays nounset\n");
}

#[test]
fn a_command_stopped_with_ctrl_z_never_fails_and_shows_its_end_after_fg() {
    let home = Home::new();
    with_zsh(&home, |client, _| {
        let (_, pane) = first_pane(client);
        // Not `cat`: macOS's own fails when its read is interrupted by being continued.
        client.type_line(&pane, "/bin/sh -c 'echo end > $HOME/started; exec sleep 2'");
        assert_eq!(client.next_status(), RUNNING);
        // It has to be the terminal's foreground program before the key means anything to it.
        home.wait_for("started");
        client.type_text(&pane, "\u{1a}");
        assert_eq!(client.next_status(), None);
        client.type_line(&pane, "fg");
        assert_eq!(client.next_status(), RUNNING);
        assert_eq!(client.next_status(), FINISHED);
    });
}

/// `exec zsh`, the usual way to load a changed configuration: the new shell sends no marks, so
/// a start with no end would leave the pane running for good.
#[test]
fn a_shell_that_replaces_itself_is_not_left_running() {
    let home = Home::new();
    with_zsh(&home, |client, _| {
        let (_, pane) = first_pane(client);
        client.type_line(&pane, "exec /bin/zsh");
        client.type_line(&pane, "print end > $HOME/replaced");
        home.wait_for("replaced");
        let record = client.call("pane.show", json!({ "target": pane }));
        assert_eq!(record["status"], Value::Null);
    });
}

/// Each start-up file says it ran, and what a person would find changed.
const RECORD: &str =
    r#"print -r -- "${(%):-%x} ZDOTDIR=${ZDOTDIR-unset} HISTFILE=${HISTFILE-unset}" >> $HOME/ran"#;

/// What the prompt has once every file has run, the environment a program gets among it.
const AT_THE_PROMPT: &str = r#"{ print -r -- "$PS1 $aliases[greet] $plain ${ZDOTDIR-unset} $HISTFILE $(env | grep -c ZDOTDIR)"; print end } > $HOME/shown"#;

/// Starts a pane and returns what [`RECORD`] and [`AT_THE_PROMPT`] wrote in it.
fn loaded(home: &Home, login_env: &[(&str, &str)], before: impl FnOnce(&Path)) -> [String; 2] {
    let mut found = [String::new(), String::new()];
    with_zsh_from(home, login_env, before, |client, _| {
        let (_, pane) = first_pane(client);
        client.type_line(&pane, AT_THE_PROMPT);
        found[1] = home.wait_for("shown");
        found[0] = std::fs::read_to_string(home.path.join("ran")).unwrap();
    });
    for name in ["ran", "shown"] {
        std::fs::remove_file(home.path.join(name)).unwrap();
    }
    found
}

/// A plain file where steg's folder goes, so that the shell starts exactly as it did before
/// steg had a part in it.
fn blocked(socket: &Path) {
    std::fs::write(steg_folder(socket), "").unwrap();
}

/// Compares a pane with steg's part to one without, given the folder the files after `.zshenv`
/// are in, and that the comparison is of a configuration that did load.
fn loads_the_same(home: &Home, folder: &str, login_env: &[(&str, &str)]) {
    for name in [".zprofile", ".zlogin"] {
        home.write(&format!("{folder}{name}"), RECORD);
    }
    home.write(
        &format!("{folder}.zshrc"),
        &format!("{RECORD}\nPS1='mine> '\nalias greet='echo hello'\n"),
    );

    let without = loaded(home, login_env, blocked);
    let with = loaded(home, login_env, |_| ());
    assert_eq!(with, without);

    let [ran, shown] = with;
    let names: Vec<_> = ran
        .lines()
        .map(|line| line.split(' ').next().unwrap().rsplit('/').next().unwrap())
        .collect();
    assert_eq!(names, [".zshenv", ".zshrc"]);
    assert!(shown.starts_with("mine>  echo hello kept "), "{shown}");
}

/// `plain` is made by a plain `typeset`, which a function would have kept to itself.
fn zshenv() -> String {
    format!("{RECORD}\ntypeset plain=kept\n")
}

#[test]
fn a_configuration_in_the_home_loads_the_same() {
    let home = Home::new();
    home.write(".zshenv", &zshenv());
    loads_the_same(&home, "", &[]);
}

#[test]
fn a_configuration_in_an_inherited_zdotdir_loads_the_same() {
    let home = Home::new();
    home.write("own/.zshenv", &zshenv());
    let own = format!("{}/own", home.str());
    loads_the_same(&home, "own/", &[("ZDOTDIR", &own)]);
}

#[test]
fn a_configuration_whose_zshenv_sets_zdotdir_loads_the_same() {
    let home = Home::new();
    home.write(
        ".zshenv",
        &format!("{}export ZDOTDIR=$HOME/own\n", zshenv()),
    );
    loads_the_same(&home, "own/", &[]);
}

/// A pane's shell is not a login shell, so this one is started by hand in a pane, with the
/// variables a pane's shell gets.
#[test]
fn a_login_shell_reads_all_four_files_in_order() {
    let home = Home::new();
    let files = [".zshenv", ".zprofile", ".zshrc", ".zlogin"];
    with_zsh(&home, |client, socket| {
        let (_, pane) = first_pane(client);
        // Once the pane's own shell has read its files, so that only the two below record.
        client.type_line(&pane, "print end > $HOME/ready");
        home.wait_for("ready");
        for name in files {
            home.write(name, &format!("{RECORD}\n"));
        }
        let mut ran = |start: &str| {
            client.type_line(
                &pane,
                &format!("{start} /bin/zsh -lic 'print end >> $HOME/ran'"),
            );
            let ran = home.wait_for("ran");
            std::fs::remove_file(home.path.join("ran")).unwrap();
            ran
        };
        let without = ran("");
        let with = ran(&format!("ZDOTDIR={}", steg_folder(socket).display()));
        assert_eq!(with, without);
        let expected = files.map(|name| format!("{}/{name}", home.str()));
        let found: Vec<_> = with.lines().map(|l| l.split(' ').next().unwrap()).collect();
        assert_eq!(found, expected);
    });
}

/// macOS clears old temporary files, and a shell pointed at a folder without steg's file would
/// read nothing of the person's.
#[test]
fn a_pane_started_after_stegs_file_is_deleted_loads_the_configuration_and_shows_a_status() {
    let home = Home::new();
    home.write(".zshrc", "greeting=hello\n");
    with_zsh(&home, |client, socket| {
        let (_, first) = first_pane(client);
        client.type_line(&first, "print end > $HOME/ready");
        home.wait_for("ready");
        assert_eq!(client.next_status(), RUNNING);
        assert_eq!(client.next_status(), FINISHED);

        std::fs::remove_file(steg_folder(socket).join(".zshenv")).unwrap();
        let split = client.call(
            "pane.split",
            json!({ "target": first, "direction": "right" }),
        );
        let second = format!("@{}", split["id"].as_str().unwrap());
        client.type_line(&second, "print \"$greeting\\nend\" > $HOME/second");
        assert_eq!(home.wait_for("second"), "hello\n");
        client.wait_until(&second, "status", "finished");
    });
}

/// Every binding of every keymap, as `bindkey -L` lists it, each line after its keymap's name.
const BINDINGS: &str = r#"{ for m in $(bindkey -l); do bindkey -M $m -L | while read -r l; do print -r -- "$m: $l"; done; done; print end } > $HOME/bound"#;

/// `type-as-in-any-mac-terminal` R12. The person binds the keys in one keymap, and steg's part
/// in the other, which they left alone.
#[test]
fn ctrl_x_delete_is_bound_only_where_the_person_has_not_bound_it() {
    let home = Home::new();
    home.write(".zshrc", "bindkey -M emacs '^X^?' kill-word\n");
    let bound = |before: fn(&Path)| {
        let mut found = String::new();
        with_zsh_from(&home, &[], before, |client, _| {
            let (_, pane) = first_pane(client);
            client.type_line(&pane, BINDINGS);
            found = home.wait_for("bound");
        });
        std::fs::remove_file(home.path.join("bound")).unwrap();
        found
    };

    let without = bound(blocked);
    let with = bound(|_| ());
    let kept = r#"emacs: bindkey -M emacs "^X^?" kill-word"#;
    assert!(without.lines().any(|line| line == kept), "{without}");
    let added = r#"viins: bindkey -M viins "^X^?" backward-kill-line"#;
    assert!(with.lines().any(|line| line == added), "{with}");
    let others: Vec<_> = with.lines().filter(|line| *line != added).collect();
    assert_eq!(others, without.lines().collect::<Vec<_>>());
}
