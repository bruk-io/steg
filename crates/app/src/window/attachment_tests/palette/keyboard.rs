//! What a window that draws says of the keyboard (`trust-full-screen-programs` R11).

use serde_json::Value;

use super::*;

impl Shown<'_> {
    /// What has been said of the keyboard since this was last asked.
    fn said(&mut self) -> Vec<bool> {
        self.cx.run_until_parked();
        let server = &mut self.server;
        self.window.update(self.cx, |window, _| {
            attachment_of(&mut window.phase)
                .writer
                .send_input(7, b"mark".to_vec());
        });
        let mut said = Vec::new();
        loop {
            match server.next() {
                Sent::Call(method, params) if method == "session.declare-keyboard" => {
                    said.push(params.get("keyboard").and_then(Value::as_bool).unwrap());
                }
                Sent::Call(..) => {}
                Sent::Typed { .. } => return said,
            }
        }
    }
}

#[gpui::test]
fn the_keyboard_is_declared_as_the_window_gets_and_loses_it_and_not_for_its_own_fields(
    cx: &mut TestAppContext,
) {
    let mut shown = Shown::new(cx);
    shown.said();

    shown.with(|_, window, _| window.activate_window());
    shown.with(|_, window, _| window.refresh());
    assert_eq!(shown.said(), [true]);

    shown.with(|window, _, cx| {
        window.phase.open_find();
        cx.notify();
    });
    assert!(shown.with(|window, _, _| attachment_of(&mut window.phase).find.is_some()));
    assert_eq!(shown.said(), [] as [bool; 0]);

    shown.with(|window, _, cx| {
        window.phase.open_palette();
        cx.notify();
    });
    assert!(shown.with(|window, _, _| window.phase.palette().is_some()));
    assert_eq!(shown.said(), [] as [bool; 0]);

    shown.cx.deactivate_window();
    shown.with(|_, window, _| window.refresh());
    assert_eq!(shown.said(), [false]);
}
