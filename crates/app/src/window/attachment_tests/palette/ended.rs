//! Return in a pane whose program has ended, with a server that answers only when it is told to:
//! each way a Return could run something nobody asked for, and what each answer leaves drawn. It
//! is with the palette's tests for their window, which draws and dispatches for real.

use super::*;
use crate::ended::Offer;
use crate::window::offer;

const EXITED: EndReason = EndReason::ProgramExited { exit_code: 0 };

/// Pane 1, current, and pane 2, whose program always runs.
struct Panes<'a>(Shown<'a>);

impl<'a> Panes<'a> {
    fn running(cx: &'a mut TestAppContext) -> Self {
        let (mut phase, server) = two_panes_with_history([None, None]);
        let attachment = attachment_of(&mut phase);
        attachment.sessions = both_sessions().to_vec();
        attachment.tabs = both_tabs(second_tab()).to_vec();
        Self(Shown::of((phase, server), cx))
    }

    /// Pane 1's program has ended, and its offer has just been drawn.
    fn ended(cx: &'a mut TestAppContext) -> Self {
        let mut panes = Self::running(cx);
        panes.end(EXITED);
        panes
    }

    fn phase<R>(&mut self, act: impl FnOnce(&mut Phase, &mut FakeServer) -> R) -> R {
        let server = &mut self.0.server;
        let done = self.0.window.update(self.0.cx, |window, cx| {
            cx.notify();
            act(&mut window.phase, server)
        });
        self.0.cx.run_until_parked();
        done
    }

    fn end(&mut self, reason: EndReason) {
        self.phase(|phase, _| {
            let stream = attachment_of(phase).panes[&pane(1)].stream;
            phase.handle_ended(stream, reason);
        });
    }

    fn wait(&mut self, millis: u64) {
        let clock = &self.0.clock.0;
        clock.set(clock.get() + Duration::from_millis(millis));
    }

    fn press(&mut self, source: &'static str) {
        self.0.press(source, false);
    }

    /// A Return pressed long after the last key.
    fn wait_and_return(&mut self) {
        self.wait(2000);
        self.press("enter");
    }

    /// The runs asked for since this was last called, by pane.
    fn asked(&mut self) -> Vec<(String, u64)> {
        self.phase(|phase, server| {
            attachment_of(phase).writer.send_input(8, b"mark".to_vec());
            let mut asked = Vec::new();
            loop {
                match server.next() {
                    Sent::Typed { bytes, .. } if bytes == b"mark" => return asked,
                    Sent::Call(method, params) if method == "pane.start" => {
                        let target = params["target"].as_str().expect("a target").to_owned();
                        asked.push((target, params["run"].as_u64().expect("a run")));
                    }
                    Sent::Call(..) | Sent::Typed { .. } => {}
                }
            }
        })
    }

    #[track_caller]
    fn assert_nothing_is_run(&mut self, what: &str) {
        assert_eq!(self.asked(), [], "{what}");
    }

    /// One Return, after the wait, asks once.
    #[track_caller]
    fn assert_the_next_return_runs(&mut self, run: u64) {
        self.wait_and_return();
        assert_eq!(self.asked(), [(pane_target(1, 1), run)]);
    }

    fn answer(&mut self, response: Response) {
        self.phase(|phase, server| answer_next(server, phase, "pane.start", response));
    }

    /// Answers the re-read of the tab shown, and the `pane.attach` for pane 1 with this stream
    /// and run.
    fn attach_again(&mut self, stream: u32, run: u64) {
        self.phase(|phase, server| {
            read_tabs(phase, server);
            attach_with(phase, server, stream, Some(run));
        });
    }

    fn offer(&mut self) -> Option<Offer> {
        self.phase(|phase, _| {
            let attachment = attachment_of(phase);
            offer(attachment, &attachment.panes[&pane(1)])
        })
    }

    fn is_ended(&mut self) -> bool {
        self.phase(|phase, _| ended(phase, 1).is_some())
    }
}

fn read_tabs(phase: &mut Phase, server: &mut FakeServer) {
    let sessions = json!(both_sessions());
    answer_next(server, phase, "session.list", Response::Ok(sessions));
    let tabs = json!(both_tabs(second_tab()));
    answer_next(server, phase, "tab.list", Response::Ok(tabs));
}

fn attach_with(phase: &mut Phase, server: &mut FakeServer, stream: u32, run: Option<u64>) {
    server.read_to_an_attach();
    server.connection.open_stream(stream);
    let attached = steg_sdk::PaneAttached {
        run,
        ..sample_attached(stream)
    };
    server.answer(phase, "pane.attach", Response::Ok(json!(attached)));
}

fn runs(id: u64) -> TreeEvent {
    TreeEvent::PaneStatusChanged {
        pane: pane(id),
        status: Some(Status::Running),
    }
}

fn exits(id: u64) -> TreeEvent {
    TreeEvent::PaneExited {
        pane: pane(id),
        exit_code: 0,
    }
}

fn error(code: ErrorCode) -> Response {
    Response::Error(ApiError::new(code, "refused"))
}

#[gpui::test]
fn one_return_after_half_a_second_asks_once(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.press("enter");
    panes.wait(499);
    panes.press("enter");
    panes.wait(499);
    panes.assert_nothing_is_run("each key begins the half second again");
    panes.press("enter");
    panes.assert_nothing_is_run("still too soon");
    panes.wait(500);
    panes.press("enter");
    assert_eq!(panes.asked(), [(pane_target(1, 1), 1)]);
    panes.press("enter");
    panes.wait_and_return();
    panes.assert_nothing_is_run("one is on its way");
}

#[gpui::test]
fn any_other_key_begins_the_half_second_again(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    for other in ["left", "escape", "ctrl-a", "cmd-c", "f5", "shift-enter"] {
        panes.wait(2000);
        panes.press(other);
        panes.wait(499);
        panes.press("enter");
        panes.assert_nothing_is_run(other);
    }
    panes.wait_and_return();
    assert_eq!(panes.asked().len(), 1);
}

#[gpui::test]
fn a_return_held_from_before_runs_nothing(cx: &mut TestAppContext) {
    let mut panes = Panes::running(cx);
    panes.press("enter");
    panes.end(EXITED);
    for _ in 0..3 {
        panes.wait(2000);
        panes.0.press("enter", true);
    }
    panes.assert_nothing_is_run("held since before the end");
    panes.0.let_go("enter");
    panes.assert_the_next_return_runs(1);
}

#[gpui::test]
fn a_return_held_from_another_pane_runs_nothing(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.press("cmd-alt-right");
    panes.press("enter");
    panes.0.click(20.0, 200.0, 1);
    panes.wait(2000);
    panes.0.press("enter", true);
    panes.assert_nothing_is_run("held from pane 2");
    panes.assert_the_next_return_runs(1);
}

#[gpui::test]
fn a_return_that_ends_typed_text_runs_nothing_and_the_next_does(cx: &mut TestAppContext) {
    let mut panes = Panes::running(cx);
    let mut run = 1;
    let mut end_and_return = |before: &[&'static str], after: &[&'static str]| {
        for key in before {
            panes.press(key);
        }
        panes.end(EXITED);
        for key in after {
            panes.press(key);
        }
        panes.wait_and_return();
        panes.assert_nothing_is_run(&format!("{before:?} {after:?}"));
        panes.assert_the_next_return_runs(run);
        panes.answer(done());
        run += 1;
        panes.attach_again(20 + u32::try_from(run).expect("small"), run);
        assert!(!panes.is_ended());
    };
    end_and_return(&["l", "s"], &[]);
    end_and_return(&[], &["l", "s"]);
    end_and_return(&["l"], &["s"]);
}

#[gpui::test]
fn a_line_given_up_leaves_the_first_return_free(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    for (run, key) in (1..).zip(["ctrl-c", "ctrl-d", "ctrl-u"]) {
        panes.press("l");
        panes.press("s");
        panes.press(key);
        panes.assert_the_next_return_runs(run);
        panes.answer(done());
        let stream = 20 + u32::try_from(run).expect("small");
        panes.attach_again(stream, run + 1);
        panes.end(EXITED);
    }
}

#[gpui::test]
fn text_typed_to_a_full_screen_program_is_no_line_but_after_it_died_there_it_is(
    cx: &mut TestAppContext,
) {
    let mut panes = Panes::running(cx);
    let on_alternate_screen = |phase: &mut Phase, _: &mut FakeServer| {
        let mut screen = screen(0, vec![line(0)], None);
        screen.alternate_screen = true;
        let state = attachment_of(phase).panes.get_mut(&pane(1));
        apply_update(
            state.expect("pane 1"),
            ScreenUpdate::Full { screen, seq: 9 },
        );
    };
    panes.phase(on_alternate_screen);
    panes.press("q");
    panes.end(EXITED);
    panes.assert_the_next_return_runs(1);
    panes.answer(done());
    panes.attach_again(21, 2);

    panes.phase(on_alternate_screen);
    panes.end(EXITED);
    panes.press("q");
    panes.wait_and_return();
    panes.assert_nothing_is_run("typed after it died");
}

#[gpui::test]
fn a_paste_or_an_input_methods_return_runs_nothing(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.wait(2000);
    panes.phase(|phase, _| phase.paste(Some("ls\n")));
    panes.wait_and_return();
    panes.assert_nothing_is_run("pasted");

    panes.0.compose("ka");
    panes.wait_and_return();
    panes.assert_nothing_is_run("composing");
    panes.0.commit("\u{304b}");
    panes.wait_and_return();
    panes.assert_nothing_is_run("ends the text it made");
    panes.assert_the_next_return_runs(1);
}

/// Each is pressed with the offer long on screen, and closed or answered by the key named.
#[gpui::test]
fn a_return_for_the_palette_or_the_find_field_runs_nothing(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    for (open, close) in [("cmd-p", "escape"), ("cmd-f", "escape"), ("cmd-f", "cmd-f")] {
        panes.wait(2000);
        panes.press(open);
        panes.wait_and_return();
        panes.0.press("enter", true);
        panes.press("cmd-p");
        panes.press("escape");
        panes.press(open);
        panes.wait(2000);
        panes.press(close);
        panes.0.press("enter", true);
        panes.press("enter");
        panes.assert_nothing_is_run(open);
        panes.press("escape");
        panes.0.let_go("escape");
    }
    panes.assert_the_next_return_runs(1);
}

/// While what is typed is for a tab or a pane on its way.
#[gpui::test]
fn a_return_for_what_is_on_its_way_runs_nothing(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.press("cmd-d");
    panes.wait_and_return();
    panes.assert_nothing_is_run("a split");
    panes.phase(|phase, server| answer_next(server, phase, "pane.split", refused()));
    panes.press("cmd-t");
    panes.wait_and_return();
    panes.assert_nothing_is_run("a new tab");
    panes.phase(|phase, server| answer_next(server, phase, "tab.new", refused()));
    panes.assert_the_next_return_runs(1);
}

#[gpui::test]
fn a_return_with_the_offer_scrolled_away_only_brings_it_back(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    let is_scrolled = |phase: &mut Phase, _: &mut FakeServer| {
        let state = &attachment_of(phase).panes[&pane(1)];
        view_top(state) != state.model.borrow().top_row()
    };
    panes.phase(|phase, _| {
        phase.scroll(&wheel(20.0, 3.0, TouchPhase::Moved));
    });
    // The rows gone to are drawn once they have come.
    panes.phase(|phase, server| {
        let row = |offset| (RowId { epoch: 0, offset }, line(offset));
        let page = Page {
            wraps: Vec::new(),
            rows: (0..100).map(row).collect(),
        };
        answer_next(server, phase, "pane.page", Response::Ok(json!(page)));
    });
    assert!(panes.phase(is_scrolled));
    panes.wait_and_return();
    panes.assert_nothing_is_run("scrolled away");
    assert!(!panes.phase(is_scrolled));
    panes.press("enter");
    panes.assert_nothing_is_run("only just back");
    panes.assert_the_next_return_runs(1);
}

/// What is drawn of a pane is made anew when its tab is shown again. Its open line must not be.
#[test]
fn a_line_is_still_open_after_another_tab_was_shown() {
    let (mut phase, mut server) = two_tabs();
    end_program(&mut phase, 1);
    phase.type_key(&key("l"));
    for (tab, panes) in [(2, [3, 4]), (1, [1, 2])] {
        phase.handle_tree_event(&tab_focused(tab));
        while server.next() != list_sessions() {}
        server.list_all(&mut phase, &[session_record(1, tab)]);
        let tabs = json!(both_tabs(second_tab()));
        answer_next(&mut server, &mut phase, "tab.list", Response::Ok(tabs));
        for id in panes {
            server.read_to_an_attach();
            let stream = u32::try_from(tab * 100 + id).expect("small");
            server.attach_on(&mut phase, stream);
        }
        assert_eq!(shown(&phase).0, tab);
    }
    assert!(attachment_of(&mut phase).lines.is_open(pane(1)));
}

/// Granted, or refused as the pane has run since: both follow the pane, and neither says that it
/// could not be run. The old run stays drawn until the new one is here, and takes no keys.
#[gpui::test]
fn a_pane_run_again_is_attached_to_again_whoever_ran_it(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    let answers = [done(), error(ErrorCode::ProgramRunning)];
    for (run, answer) in (1..).zip(answers) {
        panes.assert_the_next_return_runs(run);
        panes.answer(answer);
        assert!(panes.is_ended());
        assert_eq!(panes.offer(), Some(Offer::RunAgain));
        panes.press("a");
        let stream = 20 + u32::try_from(run).expect("small");
        panes.attach_again(stream, run + 1);
        assert!(!panes.is_ended());
        panes.press("b");
        let sent = panes.phase(|_, server| server.next_typed());
        assert_eq!(sent, typed(stream, b"b"));
        // Its own number is the one named next.
        panes.end(EXITED);
        panes.press("enter");
    }
    panes.assert_the_next_return_runs(3);
}

/// The server keeps one stream for a pane, so the old one is let go of before the new is asked for.
#[gpui::test]
fn the_old_stream_is_let_go_of_before_the_new_is_asked_for(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.assert_the_next_return_runs(1);
    panes.answer(done());
    let calls = panes.phase(|phase, server| {
        read_tabs(phase, server);
        let mut calls = Vec::new();
        while calls.last().is_none_or(|last| last != "pane.attach") {
            if let Sent::Call(method, _) = server.next() {
                calls.push(method);
            }
        }
        calls
    });
    assert_eq!(calls, ["pane.detach", "pane.attach"]);
}

#[gpui::test]
fn one_that_cannot_be_run_says_so_and_can_be_tried_again(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.assert_the_next_return_runs(1);
    panes.answer(error(ErrorCode::ProgramFailed));
    assert_eq!(panes.offer(), Some(Offer::TryAgain));
    panes.press("enter");
    panes.assert_nothing_is_run("the new words are only just drawn");
    panes.assert_the_next_return_runs(1);
}

#[gpui::test]
fn a_server_too_old_to_run_it_again_is_said_and_not_asked_twice(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.assert_the_next_return_runs(1);
    panes.answer(error(ErrorCode::BadRequest));
    assert_eq!(panes.offer(), Some(Offer::TooOld));
    panes.wait_and_return();
    panes.assert_nothing_is_run("it does not know how");

    // One that numbers no runs is not asked at all.
    panes.phase(|phase, _| {
        let state = attachment_of(phase).panes.get_mut(&pane(1));
        let state = state.expect("pane 1");
        (state.run, state.refusal) = (None, None);
    });
    assert_eq!(panes.offer(), Some(Offer::TooOld));
    panes.wait_and_return();
    panes.assert_nothing_is_run("its runs have no numbers");
}

/// Another window ran it: nothing was pressed here.
#[gpui::test]
fn a_run_another_window_began_is_followed(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.phase(|phase, _| {
        phase.handle_tree_event(&exits(1));
        phase.handle_tree_event(&runs(1));
    });
    panes.attach_again(21, 2);
    assert!(!panes.is_ended());
}

/// The event that a pane runs again can come before the end of the run before it, which is on that
/// run's own stream.
#[gpui::test]
fn a_run_heard_of_before_the_last_ones_end_is_followed(cx: &mut TestAppContext) {
    let mut panes = Panes::running(cx);
    panes.phase(|phase, server| {
        phase.handle_tree_event(&exits(1));
        phase.handle_tree_event(&runs(1));
        // Nothing has ended here yet, so there is nothing to attach to again.
        for _ in 0..2 {
            read_tabs(phase, server);
        }
        assert!(matches!(
            attachment_of(phase).reconciliation,
            Reconciliation::Idle
        ));
    });
    panes.end(EXITED);
    panes.attach_again(21, 2);
    assert!(!panes.is_ended());
}

/// The attach was answered from run 1, and its updates are those of run 2. When that ends, the
/// pane is attached to once more, and only then is its number known.
#[gpui::test]
fn a_pane_attached_to_as_it_was_run_again_gets_its_new_number(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.phase(|phase, server| {
        phase.handle_tree_event(&exits(1));
        phase.handle_tree_event(&runs(1));
        read_tabs(phase, server);
        server.read_to_an_attach();
        phase.handle_tree_event(&exits(1));
        phase.handle_tree_event(&runs(1));
        attach_with(phase, server, 21, Some(2));
        read_tabs(phase, server);
    });
    assert!(!panes.is_ended());
    panes.end(EXITED);
    panes.attach_again(22, 3);
    panes.end(EXITED);
    panes.assert_the_next_return_runs(3);
}

/// A shell says that it runs for each command: its pane is not attached to again for that.
#[gpui::test]
fn a_running_status_alone_is_not_a_new_run(cx: &mut TestAppContext) {
    let mut panes = Panes::running(cx);
    panes.phase(|phase, _| {
        phase.handle_tree_event(&runs(1));
        assert!(attachment_of(phase).reran.is_empty());
    });
}

#[gpui::test]
fn a_program_run_again_after_its_attach_failed_is_followed_by_the_next_return(
    cx: &mut TestAppContext,
) {
    let mut panes = Panes::ended(cx);
    panes.assert_the_next_return_runs(1);
    panes.answer(done());
    panes.phase(|phase, server| {
        for _ in 0..3 {
            answer_next(server, phase, "session.list", refused());
        }
    });
    assert!(panes.is_ended());
    panes.assert_the_next_return_runs(1);
    panes.answer(error(ErrorCode::ProgramRunning));
    panes.attach_again(21, 2);
    assert!(!panes.is_ended());
}

#[gpui::test]
fn nothing_is_offered_without_a_server_or_for_a_closed_pane(cx: &mut TestAppContext) {
    let mut panes = Panes::running(cx);
    panes.end(EndReason::Closed);
    assert_eq!(panes.offer(), None);
    panes.wait_and_return();
    panes.assert_nothing_is_run("closed");
    panes.phase(|phase, _| {
        end_program(phase, 1);
    });
    assert_eq!(panes.offer(), Some(Offer::RunAgain));
    panes.phase(|phase, _| attachment_of(phase).session_ended = true);
    assert_eq!(panes.offer(), None);
    panes.wait_and_return();
    panes.assert_nothing_is_run("no server");
}

/// A program elsewhere ended and its pane went, which left the ended one current under a Return
/// meant for the other.
#[gpui::test]
fn a_pane_made_current_by_the_server_is_seen_afresh(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.press("cmd-alt-right");
    panes.phase(|phase, server| answer_next(server, phase, "pane.focus", done()));
    panes.wait(2000);
    panes.phase(|phase, server| {
        phase.handle_tree_event(&focused(1));
        read_tabs(phase, server);
        assert_eq!(current_pane_for_display(attachment_of(phase)), pane(1));
    });
    panes.press("enter");
    panes.assert_nothing_is_run("it was not current");
    panes.assert_the_next_return_runs(1);
}

#[gpui::test]
fn cmd_w_closes_an_ended_pane_without_asking(cx: &mut TestAppContext) {
    let mut panes = Panes::ended(cx);
    panes.press("cmd-w");
    let sent = panes.phase(|_, server| {
        loop {
            match server.next() {
                Sent::Call(method, _) if method.ends_with("declare-size") => {}
                sent @ (Sent::Call(..) | Sent::Typed { .. }) => return sent,
            }
        }
    });
    assert_eq!(sent, call_on("pane.close", 1));
    assert_eq!(panes.0.typed(), None);
}
