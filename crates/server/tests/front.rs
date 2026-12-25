//! What a pane says it is running, and where, as a person works in a stock zsh (doc-9 R16):
//! the shell a Mac gives everyone, started as steg starts it, with nothing set up. The events
//! a client is sent and the record `pane.show` gives must say the same.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see dispatch/main.rs's own comment"
)]

#[path = "support/mod.rs"]
mod support;

#[path = "support/zsh.rs"]
mod zsh;

use serde_json::json;
use steg_sdk::TreeEvent;
use zsh::{Home, first_pane, with_zsh};

#[test]
fn a_stock_zsh_pane_follows_cd_and_names_what_it_runs() {
    let home = Home::new();
    std::fs::create_dir(home.path.join("work")).unwrap();
    with_zsh(&home, |client, _| {
        let home = home.str();
        let (pane, id) = first_pane(client);
        assert_eq!(client.shown(&id), ("zsh".to_owned(), home.to_owned()));

        client.type_line(&id, "cd work");
        let work = format!("{home}/work");
        let moved = TreeEvent::PaneCwdChanged {
            pane,
            cwd: work.clone(),
        };
        assert_eq!(client.next_change(), moved);
        assert_eq!(client.shown(&id), ("zsh".to_owned(), work.clone()));

        let titled = |title: &str| TreeEvent::PaneTitleChanged {
            pane,
            title: title.to_owned(),
        };
        client.type_line(&id, "cat");
        assert_eq!(client.next_change(), titled("cat"));
        assert_eq!(client.shown(&id), ("cat".to_owned(), work.clone()));

        // Ctrl-D, which ends `cat` and brings the prompt back.
        client.call("pane.send", json!({ "target": id, "text": "\u{4}" }));
        assert_eq!(client.next_change(), titled("zsh"));
        assert_eq!(client.shown(&id), ("zsh".to_owned(), work));
    });
}

/// A stock zsh reports no folder of its own, so what a split or a new tab goes by has to be
/// what the caption shows.
#[test]
fn a_split_and_a_new_tab_open_in_the_folder_the_pane_shows() {
    let home = Home::new();
    std::fs::create_dir(home.path.join("work")).unwrap();
    with_zsh(&home, |client, _| {
        let (_, id) = first_pane(client);
        let work = format!("{}/work", home.str());
        client.type_line(&id, "cd work");
        client.wait_until(&id, "cwd", &work);

        // The new tab is made with the first pane current, before the split takes its place.
        let tab = client.call("tab.new", json!({ "target": "1", "program": ["/bin/pwd"] }));
        let tab = format!("@{}", tab["id"].as_str().unwrap());
        let split = json!({ "target": id, "direction": "right", "program": ["/bin/pwd"] });
        let split = client.call("pane.split", split);
        let panes = client.call("pane.list", json!({ "target": tab }));
        for pane in [&panes[0], &split] {
            let pane = format!("@{}", pane["id"].as_str().unwrap());
            client.call("pane.wait", json!({ "target": pane, "for": "exit" }));
            let printed = client.call("pane.capture", json!({ "target": pane }));
            assert_eq!(printed.as_str().unwrap().lines().next(), Some(&*work));
        }
    });
}
