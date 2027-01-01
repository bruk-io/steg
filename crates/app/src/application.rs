//! The app around its window: opening it, opening it again from the Dock, and quitting.
//!
//! The app stays in the Dock once its window is closed, as macOS apps do. Quitting ends only
//! this process: the server and what runs in it are not the app's to stop (doc-8 R2).

use gpui::{App, KeyBinding, Menu, MenuItem, actions};

use crate::{bar_setting, window};

actions!(steg, [Quit]);

/// Runs the app until it is quit.
pub fn run() {
    let application = gpui_platform::application();
    application.on_reopen(|cx| {
        open_unless_one_is(cx, |cx| {
            if let Err(error) = window::open(cx) {
                eprintln!("steg-app: failed to open window: {error}");
            }
        });
    });
    application.run(|cx: &mut App| {
        make_quittable(cx, App::quit);
        cx.set_global(bar_setting::Remembered::default());
        if let Err(error) = window::open(cx) {
            eprintln!("steg-app: failed to open window: {error}");
            cx.quit();
        }
    });
}

/// Opens a window for a click on the Dock icon, unless there is one. macOS reports the click for
/// a minimized window too, which it brings back by itself.
fn open_unless_one_is(cx: &mut App, open: impl FnOnce(&mut App)) {
    if cx.windows().is_empty() {
        open(cx);
    }
}

/// Gives the app its menu, with Quit alone in it, and Cmd-Q, which the menu shows and which
/// works with no window open. `quit` is [`App::quit`], or what a test puts in its place.
fn make_quittable(cx: &mut App, quit: impl Fn(&App) + 'static) {
    cx.on_action(move |_: &Quit, cx| quit(cx));
    // Before the menu, which reads its items' keys as it is made.
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus([Menu::new("steg").items([MenuItem::action("Quit steg", Quit)])]);
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use gpui::{
        AnyWindowHandle, Context, Empty, FocusHandle, IntoElement, KeyDownEvent, OwnedMenuItem,
        Render, TestAppContext, Window, div, prelude::*,
    };

    use super::{Quit, make_quittable, open_unless_one_is};

    /// Hears every key that is not taken before it, as the terminal does.
    struct Listener {
        focus: FocusHandle,
        heard: Rc<RefCell<Vec<String>>>,
    }

    impl Render for Listener {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let heard = Rc::clone(&self.heard);
            div().size_full().track_focus(&self.focus).on_key_down(
                move |event: &KeyDownEvent, _, _| {
                    heard.borrow_mut().push(event.keystroke.key.clone());
                },
            )
        }
    }

    /// An app that counts how often it is told to quit.
    fn quittable(cx: &mut TestAppContext) -> Rc<Cell<usize>> {
        let quits = Rc::new(Cell::new(0));
        let counted = Rc::clone(&quits);
        cx.update(|cx| make_quittable(cx, move |_| counted.set(counted.get() + 1)));
        quits
    }

    fn open_empty(cx: &mut gpui::App) {
        cx.open_window(gpui::WindowOptions::default(), |_, cx| cx.new(|_| Empty))
            .expect("a test window always opens");
    }

    #[test]
    fn a_closed_window_is_opened_again_and_an_open_one_is_left_alone() {
        let mut cx = TestAppContext::single();
        cx.update(|cx| open_unless_one_is(cx, open_empty));
        assert_eq!(cx.windows().len(), 1, "none was open");

        cx.update(|cx| open_unless_one_is(cx, open_empty));
        assert_eq!(cx.windows().len(), 1, "one was open");

        let window = cx.windows()[0];
        cx.update_window(window, |_, window, _| window.remove_window())
            .expect("the window is open");
        assert_eq!(cx.windows().len(), 0, "closed");
        cx.update(|cx| open_unless_one_is(cx, open_empty));
        assert_eq!(cx.windows().len(), 1, "opened again");
    }

    #[test]
    fn command_q_quits_and_takes_no_other_key() {
        let mut cx = TestAppContext::single();
        let quits = quittable(&mut cx);
        let heard = Rc::new(RefCell::new(Vec::new()));
        let window: AnyWindowHandle = cx
            .add_window(|window, cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                Listener {
                    focus,
                    heard: Rc::clone(&heard),
                }
            })
            .into();

        let others = [
            "q",
            "ctrl-q",
            "alt-q",
            "shift-q",
            "cmd-shift-q",
            "ctrl-cmd-q",
        ];
        cx.simulate_keystrokes(window, &others.join(" "));
        assert_eq!(quits.get(), 0);
        assert_eq!(heard.borrow().len(), others.len(), "{:?}", heard.borrow());

        cx.simulate_keystrokes(window, "cmd-q");
        assert_eq!(quits.get(), 1);
        assert_eq!(heard.borrow().len(), others.len(), "Cmd-Q goes no further");
    }

    #[test]
    fn the_menu_holds_quit_alone_and_it_works_with_no_window_open() {
        let mut cx = TestAppContext::single();
        let quits = quittable(&mut cx);
        cx.update(|cx| {
            let menus = cx.get_menus().expect("the app has a menu bar");
            let [menu] = menus.as_slice() else {
                panic!("one menu, not {}", menus.len());
            };
            let [OwnedMenuItem::Action { name, action, .. }] = menu.items.as_slice() else {
                panic!("one item, and it does something");
            };
            assert_eq!(name, "Quit steg");
            assert!(action.partial_eq(&Quit));
            assert!(cx.windows().is_empty());
            assert!(cx.is_action_available(action.as_ref()));
            cx.dispatch_action(action.as_ref());
        });
        assert_eq!(quits.get(), 1);
    }
}
