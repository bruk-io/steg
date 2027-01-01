//! Renaming a tab or a session where its name is, and all that is decided about it without a
//! window: what the field holds, what a key means to it, what a save sends, and which state the
//! renaming is in.
//!
//! The design: `States.dc.html`, "Renaming a tab or a session". The rules are R3, R4, R6, R8 and
//! R10 of `intent/rename-tabs-and-sessions-in-the-window/spec.md`. The editing follows GPUI's
//! `examples/input.rs` (decision-11).
//!
//! Every offset is in bytes of the text, but those an input method gives and is given, which are
//! in UTF-16 code units.

use std::ops::Range;

use gpui::{Keystroke, Modifiers};
use serde_json::Value;
use steg_sdk::{SessionId, TabId};
use unicode_segmentation::UnicodeSegmentation;

use crate::client::CallTag;
use crate::palette;

/// What a key means to the open field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Key {
    Text(String),
    Left,
    Right,
    Backspace,
    ForwardDelete,
    SelectAll,
    Copy,
    Cut,
    Paste,
    /// Return.
    Save,
    /// Escape.
    Cancel,
    /// Ends what an input method is composing, and nothing else.
    EndComposition,
    /// The input method's: it gives back text, or starts composing. The only one to pass on.
    ForInputMethod,
    /// Nothing, but it is still taken: passed on, it could come back as text.
    Nothing,
}

/// What `keystroke` means to the open field. `is_held` is a key repeating: only what types,
/// moves or deletes does anything again. Of what is typed it reads what the palette does.
pub(crate) fn meaning(keystroke: &Keystroke, is_held: bool, is_composing: bool) -> Key {
    let modifiers = keystroke.modifiers;
    let is_plain =
        !(modifiers.control || modifiers.alt || modifiers.platform || modifiers.function);
    let once = |key| if is_held { Key::Nothing } else { key };
    if modifiers == Modifiers::command() {
        match keystroke.key.as_str() {
            "a" => return once(Key::SelectAll),
            "c" => return once(Key::Copy),
            "x" => return once(Key::Cut),
            "v" => return once(Key::Paste),
            _ => return Key::Nothing,
        }
    }
    match keystroke.key.as_str() {
        "enter" | "escape" if is_composing => Key::EndComposition,
        "enter" if is_plain => once(Key::Save),
        "escape" => once(Key::Cancel),
        "left" if is_plain && !is_composing => Key::Left,
        "right" if is_plain && !is_composing => Key::Right,
        "backspace" if is_plain && !is_composing => Key::Backspace,
        "delete" if is_plain && !is_composing => Key::ForwardDelete,
        _ => match palette::meaning(keystroke, is_held, is_composing) {
            palette::Key::Text(text) => Key::Text(text),
            palette::Key::ForInputMethod => Key::ForInputMethod,
            palette::Key::Backspace
            | palette::Key::Up
            | palette::Key::Down
            | palette::Key::Choose
            | palette::Key::Close
            | palette::Key::Paste
            | palette::Key::Clear
            | palette::Key::Actions
            | palette::Key::Settings
            | palette::Key::EndComposition
            | palette::Key::Nothing => Key::Nothing,
        },
    }
}

/// `text` with no control character, none of which the field ever holds.
fn without_controls(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

/// The byte offset in `text` of the `units`th UTF-16 code unit, or its end.
fn byte_offset(text: &str, units: usize) -> usize {
    let mut counted = 0;
    for (at, c) in text.char_indices() {
        if counted >= units {
            return at;
        }
        counted += c.len_utf16();
    }
    text.len()
}

fn byte_range(text: &str, units: &Range<usize>) -> Range<usize> {
    let start = byte_offset(text, units.start);
    start..byte_offset(text, units.end).max(start)
}

fn utf16_range(text: &str, range: &Range<usize>) -> Range<usize> {
    let units = |to: usize| text[..to].encode_utf16().count();
    units(range.start)..units(range.end)
}

/// What the field holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Field {
    /// The text it opened with.
    opened: String,
    text: String,
    /// What is selected. It is empty when there is only the caret, which is at its end.
    selection: Range<usize>,
    /// What an input method is composing.
    marked: Option<Range<usize>>,
}

impl Field {
    /// A field holding `name`, all of it selected.
    pub(crate) fn new(name: &str) -> Self {
        let text = without_controls(name);
        Self {
            opened: text.clone(),
            selection: 0..text.len(),
            text,
            marked: None,
        }
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn caret(&self) -> usize {
        self.selection.end
    }

    pub(crate) fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    pub(crate) fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    pub(crate) fn selection_utf16(&self) -> Range<usize> {
        utf16_range(&self.text, &self.selection)
    }

    pub(crate) fn marked_utf16(&self) -> Option<Range<usize>> {
        self.marked
            .as_ref()
            .map(|marked| utf16_range(&self.text, marked))
    }

    /// The text an input method asks for, and the range in its units that it is of.
    pub(crate) fn text_in(&self, units: &Range<usize>) -> (String, Range<usize>) {
        let range = byte_range(&self.text, units);
        let within = utf16_range(&self.text, &range);
        (self.text[range].to_owned(), within)
    }

    /// The caret goes to the start of a selection, or one character back.
    pub(crate) fn left(&mut self) {
        let to = if self.selection.is_empty() {
            self.before(self.caret())
        } else {
            self.selection.start
        };
        self.move_to(to);
    }

    /// The caret goes to the end of a selection, or one character on.
    pub(crate) fn right(&mut self) {
        let to = if self.selection.is_empty() {
            self.after(self.caret())
        } else {
            self.selection.end
        };
        self.move_to(to);
    }

    pub(crate) fn backspace(&mut self) {
        if self.selection.is_empty() {
            self.selection.start = self.before(self.caret());
        }
        self.put(self.selection.clone(), "");
    }

    pub(crate) fn forward_delete(&mut self) {
        if self.selection.is_empty() {
            self.selection.end = self.after(self.caret());
        }
        self.put(self.selection.clone(), "");
    }

    pub(crate) fn select_all(&mut self) {
        self.selection = 0..self.text.len();
        self.marked = None;
    }

    /// What Cmd-C copies: nothing, when nothing is selected.
    pub(crate) fn copy(&self) -> Option<&str> {
        Some(&self.text[self.selection.clone()]).filter(|copied| !copied.is_empty())
    }

    /// What Cmd-X copies, which is taken out of the field.
    pub(crate) fn cut(&mut self) -> Option<String> {
        let cut = self.copy()?.to_owned();
        self.put(self.selection.clone(), "");
        Some(cut)
    }

    /// Puts the first line of `clipboard` in place of the selection. A first line with nothing to
    /// put changes nothing.
    pub(crate) fn paste(&mut self, clipboard: &str) {
        let line = clipboard
            .split(['\n', '\r', '\u{2028}', '\u{2029}'])
            .next()
            .unwrap_or_default();
        let line = without_controls(line);
        if !line.is_empty() {
            self.put(self.target(None), &line);
        }
    }

    /// Text that was typed, or that an input method gave: in place of `range_utf16`, else of what
    /// is being composed, else of the selection.
    pub(crate) fn replace(&mut self, range_utf16: Option<Range<usize>>, text: &str) {
        self.put(self.target(range_utf16), &without_controls(text));
    }

    /// What an input method is composing, put where [`Field::replace`] would put it.
    /// `selected_utf16` is what it selects, counted from the start of `text`.
    pub(crate) fn mark(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        selected_utf16: Option<Range<usize>>,
    ) {
        let target = self.target(range_utf16);
        let start = target.start;
        let text = without_controls(text);
        self.put(target, &text);
        if text.is_empty() {
            return;
        }
        self.marked = Some(start..start + text.len());
        if let Some(selected) = selected_utf16 {
            let selected = byte_range(&text, &selected);
            self.selection = start + selected.start..start + selected.end;
        }
    }

    /// Ends the composition, keeping its text.
    pub(crate) fn unmark(&mut self) {
        self.marked = None;
    }

    /// A press at `offset`: the caret goes there, or to the start of the character it is in.
    pub(crate) fn place_caret(&mut self, offset: usize) {
        let to = self
            .text
            .grapheme_indices(true)
            .map(|(at, _)| at)
            .chain([self.text.len()])
            .take_while(|at| *at <= offset)
            .last()
            .unwrap_or(0);
        self.move_to(to);
    }

    /// What a save sends, when the thing's label is `label` now.
    pub(crate) fn save(&self, label: Option<&str>) -> Save {
        if self.text == self.opened {
            return Save::Nothing;
        }
        let name = self.text.trim();
        match (name.is_empty(), label) {
            (true, Some(_)) => Save::Unset,
            (true, None) => Save::Nothing,
            (false, _) => Save::Set(name.to_owned()),
        }
    }

    fn move_to(&mut self, to: usize) {
        self.selection = to..to;
        self.marked = None;
    }

    fn before(&self, offset: usize) -> usize {
        self.text[..offset]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(at, _)| at)
    }

    fn after(&self, offset: usize) -> usize {
        self.text[offset..]
            .graphemes(true)
            .next()
            .map_or(offset, |next| offset + next.len())
    }

    fn target(&self, range_utf16: Option<Range<usize>>) -> Range<usize> {
        range_utf16
            .map(|range| byte_range(&self.text, &range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection.clone())
    }

    /// Puts `new` in place of `range`, with the caret after it and nothing marked.
    fn put(&mut self, range: Range<usize>, new: &str) {
        let end = range.start + new.len();
        self.text.replace_range(range, new);
        self.move_to(end);
    }
}

/// What a save sends of the thing renamed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Save {
    /// No request.
    Nothing,
    /// `unset` with `label: true`.
    Unset,
    /// `set` with this label.
    Set(String),
}

impl Save {
    /// The verb to call on the thing renamed and what to give it as `label`, if anything.
    pub(crate) fn request(self) -> Option<(&'static str, Value)> {
        match self {
            Self::Nothing => None,
            Self::Unset => Some(("unset", Value::Bool(true))),
            Self::Set(name) => Some(("set", Value::String(name))),
        }
    }
}

/// What is being renamed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Thing {
    Tab {
        session: SessionId,
        tab: TabId,
    },
    #[expect(
        dead_code,
        reason = "a session is renamed from step 5 of the intent's plan"
    )]
    Session(SessionId),
}

/// The names sent by a press elsewhere, whose fields have closed.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Left {
    /// What their answers are known by.
    pub(crate) awaited: Vec<CallTag>,
    /// Why the server last refused one, until another field opens. Nothing draws it yet (R9).
    pub(crate) refusal: Option<String>,
}

/// Which state renaming is in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Renaming {
    #[default]
    Closed,
    Editing {
        thing: Thing,
        field: Field,
        /// Why the server last refused what was typed. Nothing draws it yet (R9).
        refusal: Option<String>,
    },
    /// Sent after Return, and waiting for the answer.
    Sent {
        thing: Thing,
        field: Field,
        /// What the answer is known by.
        tag: CallTag,
    },
    /// What was being renamed went away, and nothing typed reaches a program (R10).
    KeyboardHeld {
        /// The key that was down as the keyboard was taken, whose repeats are spent.
        spent: Option<String>,
    },
}

impl Renaming {
    pub(crate) fn is_closed(&self) -> bool {
        *self == Self::Closed
    }

    /// The field that takes typing.
    pub(crate) fn field(&self) -> Option<&Field> {
        match self {
            Self::Editing { field, .. } => Some(field),
            Self::Closed | Self::Sent { .. } | Self::KeyboardHeld { .. } => None,
        }
    }

    pub(crate) fn field_mut(&mut self) -> Option<&mut Field> {
        match self {
            Self::Editing { field, .. } => Some(field),
            Self::Closed | Self::Sent { .. } | Self::KeyboardHeld { .. } => None,
        }
    }

    /// What a field that is open is renaming.
    pub(crate) fn thing(&self) -> Option<Thing> {
        match self {
            Self::Editing { thing, .. } | Self::Sent { thing, .. } => Some(*thing),
            Self::Closed | Self::KeyboardHeld { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &'static str) -> Keystroke {
        Keystroke::parse(name).expect("a keystroke")
    }

    fn typed(character: &'static str) -> Keystroke {
        Keystroke {
            key_char: Some(character.to_owned()),
            ..key(character)
        }
    }

    /// A field whose text has been made `text`, after opening with `opened`.
    fn edited(opened: &str, text: &str) -> Field {
        let mut field = Field::new(opened);
        field.replace(None, text);
        field
    }

    /// A field with the caret at `at`.
    fn with_caret(text: &str, at: usize) -> Field {
        let mut field = Field::new(text);
        field.place_caret(at);
        field
    }

    #[test]
    fn each_key_has_its_meaning() {
        for (name, meant) in [
            ("left", Key::Left),
            ("right", Key::Right),
            ("backspace", Key::Backspace),
            ("delete", Key::ForwardDelete),
            ("cmd-a", Key::SelectAll),
            ("cmd-c", Key::Copy),
            ("cmd-x", Key::Cut),
            ("cmd-v", Key::Paste),
            ("enter", Key::Save),
            ("escape", Key::Cancel),
            ("cmd-w", Key::Nothing),
            ("cmd-d", Key::Nothing),
            ("up", Key::Nothing),
            ("tab", Key::Nothing),
        ] {
            assert_eq!(meaning(&key(name), false, false), meant, "{name}");
        }
        assert_eq!(meaning(&typed("b"), false, false), Key::Text("b".into()));
        assert_eq!(meaning(&typed("`"), false, false), Key::ForInputMethod);
    }

    #[test]
    fn a_held_key_moves_and_deletes_again_but_does_not_save_cancel_or_paste() {
        assert_eq!(meaning(&key("left"), true, false), Key::Left);
        assert_eq!(meaning(&key("backspace"), true, false), Key::Backspace);
        for name in ["enter", "escape", "cmd-v", "cmd-x"] {
            assert_eq!(meaning(&key(name), true, false), Key::Nothing, "{name}");
        }
    }

    #[test]
    fn while_composing_return_and_escape_end_the_composition_only() {
        assert_eq!(meaning(&key("enter"), false, true), Key::EndComposition);
        assert_eq!(meaning(&key("escape"), false, true), Key::EndComposition);
        assert_eq!(meaning(&typed("a"), false, true), Key::ForInputMethod);
        assert_eq!(meaning(&key("left"), false, true), Key::Nothing);
    }

    #[test]
    fn the_old_name_is_selected_and_typing_replaces_it() {
        let mut field = Field::new("shell");
        assert_eq!(field.selection(), 0..5);
        field.replace(None, "b");
        assert_eq!((field.text(), field.caret()), ("b", 1));
    }

    #[test]
    fn left_and_right_go_to_the_ends_of_a_selection() {
        let mut field = Field::new("shell");
        field.left();
        assert_eq!(field.selection(), 0..0);
        field.select_all();
        field.right();
        assert_eq!(field.selection(), 5..5);
    }

    #[test]
    fn the_caret_moves_by_whole_characters() {
        // An e with a combining accent, then a family of three joined into one.
        let mut field = Field::new("e\u{301}\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}");
        field.left();
        field.right();
        assert_eq!(field.caret(), 3);
        field.right();
        assert_eq!(field.caret(), field.text().len());
        field.right();
        assert_eq!(field.caret(), field.text().len());
        field.left();
        field.left();
        field.left();
        assert_eq!(field.caret(), 0);
    }

    #[test]
    fn backspace_and_forward_delete_take_a_character_on_their_side() {
        let mut field = with_caret("abcd", 2);
        field.backspace();
        assert_eq!((field.text(), field.caret()), ("acd", 1));
        field.forward_delete();
        assert_eq!((field.text(), field.caret()), ("ad", 1));
    }

    #[test]
    fn deleting_at_an_end_changes_nothing() {
        let mut field = with_caret("ab", 0);
        field.backspace();
        field.place_caret(2);
        field.forward_delete();
        assert_eq!(field.text(), "ab");
    }

    #[test]
    fn backspace_and_forward_delete_take_a_selection() {
        let mut field = Field::new("ab");
        field.backspace();
        assert_eq!(field.text(), "");
        let mut field = Field::new("ab");
        field.forward_delete();
        assert_eq!(field.text(), "");
    }

    #[test]
    fn copy_and_cut_take_the_selection() {
        let mut field = Field::new("shell");
        assert_eq!(field.copy(), Some("shell"));
        assert_eq!(field.cut().as_deref(), Some("shell"));
        assert_eq!(field.text(), "");
        assert_eq!(field.copy(), None);
        assert_eq!(field.cut(), None);
    }

    #[test]
    fn a_paste_takes_the_first_line_only() {
        let mut field = with_caret("ad", 1);
        field.paste("bc\r\nrm -rf /\n");
        assert_eq!((field.text(), field.caret()), ("abcd", 3));
    }

    #[test]
    fn a_paste_with_an_empty_first_line_changes_nothing() {
        let mut field = Field::new("shell");
        field.paste("\nbuild");
        assert_eq!(field.text(), "shell");
        assert_eq!(field.selection(), 0..5);
    }

    #[test]
    fn a_press_places_the_caret_on_a_character_boundary() {
        let mut field = Field::new("ae\u{301}b");
        field.place_caret(2);
        assert_eq!(field.selection(), 1..1);
        field.place_caret(99);
        assert_eq!(field.caret(), field.text().len());
    }

    #[test]
    fn marked_text_goes_at_the_caret_and_is_replaced_as_it_grows() {
        let mut field = with_caret("ad", 1);
        field.mark(None, "n", None);
        field.mark(None, "ni", Some(2..2));
        assert_eq!((field.text(), field.marked()), ("anid", Some(1..3)));
        field.replace(None, "\u{4f60}");
        assert_eq!((field.text(), field.marked()), ("a\u{4f60}d", None));
        assert_eq!(field.caret(), 4);
        assert_eq!(field.selection_utf16(), 2..2);
    }

    #[test]
    fn an_input_methods_offsets_are_in_utf16() {
        let mut field = Field::new("\u{1f600}");
        field.right();
        field.mark(None, "\u{4f60}\u{597d}", Some(1..2));
        assert_eq!(field.marked_utf16(), Some(2..4));
        assert_eq!(field.selection_utf16(), 3..4);
        field.replace(Some(0..2), "a");
        assert_eq!(field.text(), "a\u{4f60}\u{597d}");
    }

    #[test]
    fn marking_nothing_ends_the_composition_and_takes_its_text() {
        let mut field = with_caret("ab", 1);
        field.mark(None, "n", None);
        field.mark(None, "", None);
        assert_eq!((field.text(), field.marked()), ("ab", None));
    }

    #[test]
    fn unmarking_keeps_the_text() {
        let mut field = with_caret("a", 1);
        field.mark(None, "n", None);
        field.unmark();
        assert_eq!((field.text(), field.marked()), ("an", None));
    }

    #[test]
    fn no_control_character_gets_in() {
        let mut field = Field::new("ma\u{1b}[31min\u{7}");
        assert_eq!(field.text(), "ma[31min");
        field.replace(None, "a\tb\u{7f}");
        assert_eq!(field.text(), "ab");
        field.paste("\u{1b}c\t\u{9b}d");
        assert_eq!(field.text(), "abcd");
        field.mark(None, "\u{1b}e", None);
        assert_eq!(field.text(), "abcde");
    }

    #[test]
    fn an_unchanged_name_sends_nothing_with_or_without_a_label() {
        assert_eq!(Field::new("zsh").save(None), Save::Nothing);
        assert_eq!(Field::new("zsh").save(Some("zsh")), Save::Nothing);
        // The control character taken out on opening is no change.
        assert_eq!(Field::new("z\u{7}sh").save(Some("z\u{7}sh")), Save::Nothing);
        // Nor is it one when another client has given a name meanwhile.
        assert_eq!(Field::new("zsh").save(Some("build")), Save::Nothing);
    }

    #[test]
    fn an_emptied_name_removes_a_label_and_is_nothing_without_one() {
        for text in ["", "   "] {
            assert_eq!(edited("zsh", text).save(Some("zsh")), Save::Unset);
            assert_eq!(edited("zsh", text).save(None), Save::Nothing);
        }
    }

    #[test]
    fn a_new_name_is_set_without_the_spaces_at_its_ends() {
        let field = edited("zsh", "  my build  ");
        for label in [None, Some("zsh")] {
            assert_eq!(field.save(label), Save::Set("my build".into()));
        }
    }
}
