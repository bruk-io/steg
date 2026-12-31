//! The name field in the window: opening it, every key while it is open, and leaving it.
//! `crate::rename` decides what a key means to it and what it holds.
//!
//! While [`Renaming`] is not closed nothing typed reaches a program (R5 and R10 of
//! `intent/rename-tabs-and-sessions-in-the-window/spec.md`): `on_key_down` and the input handler
//! in `window.rs` ask it before anything else.

use super::*;
use crate::closing::Target;
use crate::client::CallTag;
use crate::rename::{self, Field, Save, Thing};

/// What the bar is told to draw in place of a tab's name, if a tab is being renamed.
pub(super) fn name_edit<'a>(
    renaming: &'a Renaming,
    drawn: &Rc<Cell<Option<Bounds<Pixels>>>>,
    cx: &Context<AppWindow>,
) -> Option<tabs::NameEdit<'a>> {
    let (Renaming::Editing {
        thing: Thing::Tab { tab, .. },
        field,
        ..
    }
    | Renaming::Sent {
        thing: Thing::Tab { tab, .. },
        field,
        ..
    }) = renaming
    else {
        return None;
    };
    let entity = cx.entity();
    Some(tabs::NameEdit {
        tab: *tab,
        field,
        drawn: Rc::clone(drawn),
        // A control, so a press on it never moves or zooms the window.
        on_press: Box::new(move |_, cx| {
            entity.update(cx, |this, _| this.strip.press_on_control());
        }),
    })
}

impl Phase {
    /// The tab to rename and the name it has now, once everything else that took the keyboard or a
    /// button has given it up. `None` with no tab to rename: no session open, or another tab or
    /// session on its way, which the one still shown is not.
    fn start_rename(&mut self) -> Option<(Thing, String)> {
        let Self::Attached(attachment) = self else {
            return None;
        };
        if attachment.palette.is_some()
            || attachment.session_ended
            || attachment.hold.is_some()
            || !may_act_on_tabs(attachment)
        {
            return None;
        }
        let tab = attachment.tab_id;
        let record = attachment.tabs.iter().find(|record| record.id == tab)?;
        let name = tabs::title(record, attachment.records.get(&record.current_pane));
        close_find(attachment);
        let_go(attachment);
        spend_key(attachment);
        let session = attachment.session_id;
        Some((Thing::Tab { session, tab }, name))
    }

    /// Whether `thing` can still be renamed: the connection is up, and its session is the open one
    /// and still has it.
    fn has(&self, thing: Thing) -> bool {
        let Self::Attached(attachment) = self else {
            return false;
        };
        let is_open = |session| {
            !attachment.session_ended
                && attachment.ended_name.is_none()
                && attachment.session_id == session
        };
        match thing {
            Thing::Tab { session, tab } => {
                is_open(session) && attachment.tabs.iter().any(|record| record.id == tab)
            }
            Thing::Session(session) => is_open(session),
        }
    }

    /// Asks the server to give `thing` what `field` holds, on the identifier the field opened on.
    /// `None` when there is nothing to ask.
    fn send_name(&mut self, thing: Thing, field: &Field) -> Option<CallTag> {
        let Self::Attached(attachment) = self else {
            return None;
        };
        // A session is renamed from step 5 of the intent's plan.
        let Thing::Tab { session, tab } = thing else {
            return None;
        };
        let record = attachment.tabs.iter().find(|record| record.id == tab)?;
        let (method, label) = match field.save(record.label.as_deref()) {
            Save::Nothing => return None,
            Save::Unset => ("tab.unset", Value::Bool(true)),
            Save::Set(name) => ("tab.set", Value::String(name)),
        };
        let params = Map::from_iter([
            (
                "target".to_owned(),
                Value::String(tab_target(session, tab)),
            ),
            ("label".to_owned(), label),
        ]);
        Some(send_call(attachment, method, params))
    }

    /// The key that is down, as far as is known.
    pub(super) fn key_down(&self) -> Option<String> {
        match self {
            Self::Attached(attachment) => attachment.key_down.clone(),
            Self::Connecting | Self::Disconnected(_) => None,
        }
    }

    /// Drops the close that waits on `tag`, if one does, so that nothing is asked about it.
    pub(super) fn forget_close(&mut self, tag: CallTag) -> bool {
        match self {
            Self::Attached(attachment) => attachment.closes.remove(&tag).is_some(),
            Self::Connecting | Self::Disconnected(_) => false,
        }
    }
}

impl AppWindow {
    /// Where what is typed now will go.
    pub(super) fn typing_target(&self) -> TypingTarget {
        TypingTarget {
            rename: self.renaming.field().is_some(),
            ..self.phase.typing_target()
        }
    }

    /// Opens the field on the current tab, and brings that into view.
    pub(super) fn open_rename(&mut self) {
        let Some((thing, name)) = self.phase.start_rename() else {
            return;
        };
        self.renaming = Renaming::Editing {
            thing,
            field: Field::new(&name),
            refusal: None,
        };
        self.tab_row.bring_again();
    }

    /// Ends renaming, sending nothing. A key held down now is not typed into a pane.
    fn close_rename(&mut self) {
        self.renaming = Renaming::Closed;
        self.rename_drawn.set(None);
        self.drop_composition();
        self.phase.ignore_key();
    }

    /// Return: sends what the field holds and waits, or closes it when there is nothing to send.
    fn save_rename(&mut self) {
        let Renaming::Editing { thing, field, .. } = &self.renaming else {
            return;
        };
        let (thing, field) = (*thing, field.clone());
        match self.phase.send_name(thing, &field) {
            Some(tag) => self.renaming = Renaming::Sent { thing, field, tag },
            None => self.close_rename(),
        }
    }

    /// The server's answer to the name sent, if `tag` is that: done closes the field, and a
    /// refusal gives it back as it was sent. Returns whether it was.
    pub(super) fn rename_answered(
        &mut self,
        tag: CallTag,
        result: &Result<Value, steg_sdk::ApiError>,
    ) -> bool {
        let Renaming::Sent {
            thing,
            field,
            tag: sent,
        } = &self.renaming
        else {
            return false;
        };
        if *sent != tag {
            return false;
        }
        match result {
            Ok(_) => self.close_rename(),
            Err(error) => {
                self.renaming = Renaming::Editing {
                    thing: *thing,
                    field: field.clone(),
                    refusal: Some(error.message.clone()),
                };
            }
        }
        true
    }

    /// A button going down at `position`, heard before anything else acts on it: outside an open
    /// field it closes it, and lets a held keyboard go. The press goes on. Returns whether
    /// anything changed.
    pub(super) fn press_while_renaming(&mut self, position: Point<Pixels>) -> bool {
        let is_left = match &self.renaming {
            Renaming::Closed => false,
            Renaming::Editing { .. } | Renaming::Sent { .. } => !self
                .rename_drawn
                .get()
                .is_some_and(|drawn| drawn.contains(&position)),
            Renaming::KeyboardHeld { .. } => true,
        };
        if is_left {
            self.close_rename();
        }
        is_left
    }

    /// Whether `event` says that what is being renamed has closed.
    pub(super) fn is_closing_what_is_renamed(&self, event: &ClientEvent) -> bool {
        let ClientEvent::Tree(event) = event else {
            return false;
        };
        let target = match self.renaming.thing() {
            Some(Thing::Tab { session, tab }) => Target::Tab { session, tab },
            Some(Thing::Session(session)) => Target::Session(session),
            None => return false,
        };
        target.is_closed_by(event)
    }

    /// Closes the field of something that has gone, and keeps the keyboard until the person acts,
    /// so that the rest of a name being typed runs nowhere (R10). `key_down` is the key that was
    /// down as it went, whose repeats do not let go.
    pub(super) fn hold_the_keyboard_if_gone(
        &mut self,
        is_closed: bool,
        key_down: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(thing) = self.renaming.thing() else {
            return;
        };
        if is_closed || !self.phase.has(thing) {
            self.renaming = Renaming::KeyboardHeld { spent: key_down };
            self.rename_drawn.set(None);
            self.drop_composition();
            cx.notify();
        }
    }

    /// A key while a name is edited or the keyboard is held. Every one is taken, but what an input
    /// method needs.
    pub(super) fn on_rename_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let is_composing = self.ime.marked_range_utf16().is_some();
        match &mut self.renaming {
            Renaming::Editing { field, .. } => {
                match rename::meaning(keystroke, event.is_held, is_composing) {
                    rename::Key::ForInputMethod => return,
                    rename::Key::EndComposition => {
                        field.unmark();
                        self.drop_composition();
                        // Held on, it would close the field.
                        self.phase.ignore_key();
                    }
                    rename::Key::Text(text) => field.replace(None, &text),
                    rename::Key::Left => field.left(),
                    rename::Key::Right => field.right(),
                    rename::Key::Backspace => field.backspace(),
                    rename::Key::ForwardDelete => field.forward_delete(),
                    rename::Key::SelectAll => field.select_all(),
                    rename::Key::Copy => {
                        if let Some(text) = field.copy() {
                            cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
                        }
                    }
                    rename::Key::Cut => {
                        if let Some(text) = field.cut() {
                            cx.write_to_clipboard(ClipboardItem::new_string(text));
                        }
                    }
                    rename::Key::Paste => {
                        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                            field.paste(&text);
                        }
                    }
                    rename::Key::Save => self.save_rename(),
                    rename::Key::Cancel => self.close_rename(),
                    rename::Key::Nothing => {}
                }
                // Select all, cut and paste end a composition in the field: the input method is
                // told too.
                let is_ended = self
                    .renaming
                    .field()
                    .is_some_and(|field| field.marked().is_none());
                if is_composing && is_ended {
                    self.drop_composition();
                }
            }
            Renaming::KeyboardHeld { spent } => {
                let spent = SpentKey {
                    down: spent.clone(),
                };
                let lets_go = matches!(keystroke.key.as_str(), "enter" | "escape");
                if lets_go && !spent.is_repeated_by(keystroke, event.is_held) {
                    if is_composing {
                        self.drop_composition();
                        self.phase.ignore_key();
                    } else {
                        self.close_rename();
                    }
                }
            }
            Renaming::Closed | Renaming::Sent { .. } => {}
        }
        cx.stop_propagation();
        cx.notify();
    }
}
