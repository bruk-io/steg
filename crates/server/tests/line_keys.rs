//! What the app sends for Cmd-Left and Cmd-Right on the main screen, Ctrl-A and Ctrl-E, moves to
//! the start and the end of the line at a stock shell prompt
//! (`intent/type-as-in-any-mac-terminal/spec.md` R9). A real server, a real `/bin/zsh` and a real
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
