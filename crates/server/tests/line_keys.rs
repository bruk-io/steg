//! What the app sends for Cmd-Left and Cmd-Right on the main screen, Ctrl-A and Ctrl-E, moves to
//! the start and the end of the line at a stock shell prompt, and what it sends for
//! Cmd-Backspace, Ctrl-X Delete, deletes back to the start of the line
//! (`intent/type-as-in-any-mac-terminal/spec.md` R9, R10). A real server, a real `/bin/zsh` and a real
//! `/bin/bash`, with a throwaway home: no file of the person running this is read.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see dispatch/main.rs's own comment"
)]

#[path = "support/mod.rs"]
mod support;
#[path = "support/zsh.rs"]
mod zsh;

use zsh::{Client, Home, first_pane, with_zsh};

/// What a pane is sent for Cmd-Left and for Cmd-Right on the main screen (`app`'s `keys.rs`).
const START_OF_LINE: &str = "\u{1}";
const END_OF_LINE: &str = "\u{5}";

/// And for Cmd-Backspace.
const DELETE_TO_START: &str = "\u{18}\u{7f}";

const LEFT: &str = "\u{1b}[D";

/// Types a line, moves to its middle, goes to each end in turn, types a mark there and runs it.
/// A mark that lands anywhere else changes what the line writes.
fn moves_to_each_end(client: &mut Client, home: &Home, pane: &str, shell: &str) {
    let start = format!("{shell}-start");
    client.type_text(
        pane,
        &format!("ne two > $HOME/{start}; echo end >> $HOME/{start}"),
    );
    client.type_text(pane, &LEFT.repeat(12));
    client.type_text(pane, START_OF_LINE);
    client.type_line(pane, "echo o");
    assert_eq!(home.wait_for(&start), "one two\n", "{shell}: start of line");

    let end = format!("{shell}-end");
    client.type_text(pane, "echo one tw");
    client.type_text(pane, &LEFT.repeat(4));
    client.type_text(pane, END_OF_LINE);
    client.type_line(pane, &format!("o > $HOME/{end}; echo end >> $HOME/{end}"));
    assert_eq!(home.wait_for(&end), "one two\n", "{shell}: end of line");
}

/// Gives the shell a prompt of `<shell>> ` and waits to see it, on the attached screen. Until a
/// shell reads keys itself the terminal does, and it takes Delete to erase the character typed
/// before it, so the key must not be typed ahead of the prompt.
fn at_a_prompt(client: &mut Client, pane: &str, shell: &str) {
    let (head, tail) = shell.split_at(1);
    // Quoted in two pieces, so that the typed command is not what is waited for.
    client.type_line(pane, &format!("PS1='{head}''{tail}> '"));
    let prompt = format!("{shell}>");
    client.wait_for_screen(|screen| {
        screen.rows.iter().any(|row| {
            let line: String = row.iter().map(|run| run.text.as_str()).collect();
            line.trim_end() == prompt
        })
    });
}

/// Types a line with words ahead of the command, moves to where the command starts, deletes to
/// the start of the line and runs what is left. Words left behind stop the command writing what
/// is looked for, and a whole line deleted writes nothing.
fn deletes_to_the_start(client: &mut Client, home: &Home, pane: &str, shell: &str) {
    at_a_prompt(client, pane, shell);
    let name = format!("{shell}-deleted");
    let kept = format!("echo kept > $HOME/{name}; echo end >> $HOME/{name}");
    client.type_text(pane, &format!("not these {kept}"));
    client.type_text(pane, &LEFT.repeat(kept.len()));
    client.type_text(pane, DELETE_TO_START);
    client.type_text(pane, "\r");
    assert_eq!(home.wait_for(&name), "kept\n", "{shell}");
}

#[test]
fn the_key_deletes_to_the_start_of_a_line_in_zsh_and_in_bash() {
    let home = Home::new();
    with_zsh(&home, |client, _| {
        let (_, pane) = first_pane(client);
        client.attach(&pane);
        deletes_to_the_start(client, &home, &pane, "zsh");

        client.type_line(&pane, "/bin/bash");
        client.type_line(&pane, "echo $BASH > $HOME/shell; echo end >> $HOME/shell");
        assert_eq!(home.wait_for("shell"), "/bin/bash\n");
        deletes_to_the_start(client, &home, &pane, "bash");
    });
}

#[test]
fn the_key_deletes_to_the_start_of_a_line_in_zsh_with_vi_bindings() {
    let home = Home::new();
    home.write(".zshrc", "bindkey -v\n");
    with_zsh(&home, |client, _| {
        let (_, pane) = first_pane(client);
        client.attach(&pane);
        client.type_line(&pane, "{ bindkey -lL main; print end } > $HOME/bindings");
        assert_eq!(home.wait_for("bindings"), "bindkey -A viins main\n");
        deletes_to_the_start(client, &home, &pane, "zsh-vi");
    });
}

#[test]
fn the_keys_move_to_each_end_of_a_line_in_zsh_and_in_bash() {
    let home = Home::new();
    with_zsh(&home, |client, _| {
        let (_, pane) = first_pane(client);
        moves_to_each_end(client, &home, &pane, "zsh");

        client.type_line(&pane, "/bin/bash");
        client.type_line(&pane, "echo $BASH > $HOME/shell; echo end >> $HOME/shell");
        assert_eq!(home.wait_for("shell"), "/bin/bash\n");
        moves_to_each_end(client, &home, &pane, "bash");
    });
}
