//! What a program has asked of the kitty keyboard protocol
//! (<https://sw.kovidgoyal.net/kitty/keyboard-protocol/>), kept beside the engine for each
//! screen (`press-shift-return-and-other-exact-keys` R2).
//!
//! The engine keeps flags of its own but reports no event for a request, so these stacks are
//! fed from the kernel's own reading of the output. They, not the engine's flags, are the
//! authority, and behave as the engine's `FlagStack` does (`third_party/ghostty/src/terminal/
//! kitty/key.zig`): a ring of eight, in which a push onto a full stack drops the oldest.

/// The protocol's flag 1, "disambiguate escape codes", the only level steg has.
const DISAMBIGUATE: u8 = 1;

const DEPTH: usize = 8;

/// Whose request an entry is: a value that is only ever compared.
pub(crate) type Group = i32;

/// The process groups that matter in a pane's terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Groups {
    /// The pane's own program's.
    pub own: i32,
    /// The one in the foreground: the same, unless a shell is running something.
    pub front: i32,
}

/// A request of the protocol, or RIS, as the engine's grammar reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Request {
    /// `CSI > flags u`.
    Push(u8),
    /// `CSI < n u`.
    Pop(u16),
    /// `CSI = flags ; mode u`.
    Set { flags: u8, mode: SetMode },
    /// `CSI ? u`, which asks what is on and changes nothing.
    Query,
    /// RIS, which empties the stacks of both screens.
    Reset,
}

/// What `CSI = flags ; mode u` does with its flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetMode {
    /// Mode 1: these flags and no other.
    Replace,
    /// Mode 2: these as well.
    Add,
    /// Mode 3: all but these.
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    flags: u8,
    group: Option<Group>,
}

/// One screen's stack. `None` is a slot nothing was asked in, which reads as no flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Stack {
    entries: [Option<Entry>; DEPTH],
    top: usize,
}

impl Stack {
    fn flags(&self) -> u8 {
        self.entries[self.top].map_or(0, |entry| entry.flags)
    }

    fn push(&mut self, flags: u8, group: Option<Group>) {
        self.top = (self.top + 1) % DEPTH;
        self.entries[self.top] = Some(Entry { flags, group });
    }

    fn pop(&mut self, count: u16) {
        if usize::from(count) >= DEPTH {
            *self = Self::default();
            return;
        }
        for _ in 0..count {
            self.entries[self.top] = None;
            self.top = (self.top + DEPTH - 1) % DEPTH;
        }
    }

    fn set(&mut self, flags: u8, mode: SetMode, group: Option<Group>) {
        let flags = match mode {
            SetMode::Replace => flags,
            SetMode::Add => self.flags() | flags,
            SetMode::Remove => self.flags() & !flags,
        };
        self.entries[self.top] = Some(Entry { flags, group });
    }

    /// The entries, from the top down. They sit together: a pop empties what it passes.
    fn downward(&self) -> impl Iterator<Item = Entry> {
        (0..DEPTH).map_while(|below| self.entries[(self.top + DEPTH - below) % DEPTH])
    }

    /// Takes out every entry of `groups`, from under the top too, and closes the gaps.
    fn drop_groups(&mut self, groups: &[Group]) {
        let asked_by_one = |entry: &Entry| entry.group.is_some_and(|by| groups.contains(&by));
        if !self.downward().any(|entry| asked_by_one(&entry)) {
            return;
        }
        let kept: Vec<Entry> = self
            .downward()
            .filter(|entry| !asked_by_one(entry))
            .collect();
        *self = Self::default();
        for entry in kept.into_iter().rev() {
            self.push(entry.flags, entry.group);
        }
    }
}

/// The stacks of the primary and the alternate screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Keyboard {
    primary: Stack,
    alternate: Stack,
}

impl Keyboard {
    /// Applies a request made by `group` on the screen that `alternate` names.
    pub(crate) fn apply(&mut self, request: Request, alternate: bool, group: Option<Group>) {
        let stack = if alternate {
            &mut self.alternate
        } else {
            &mut self.primary
        };
        match request {
            Request::Push(flags) => stack.push(flags, group),
            Request::Pop(count) => stack.pop(count),
            Request::Set { flags, mode } => stack.set(flags, mode, group),
            Request::Query => {}
            Request::Reset => *self = Self::default(),
        }
    }

    /// Takes out, on both screens, every entry that one of `groups` asked for.
    pub(crate) fn drop_groups(&mut self, groups: &[Group]) {
        self.primary.drop_groups(groups);
        self.alternate.drop_groups(groups);
    }

    /// The groups that have an entry on either screen, each once.
    pub(crate) fn groups(&self) -> Vec<Group> {
        let mut groups: Vec<Group> = self
            .primary
            .downward()
            .chain(self.alternate.downward())
            .filter_map(|entry| entry.group)
            .collect();
        groups.sort_unstable();
        groups.dedup();
        groups
    }

    /// The flags at the top of a screen's stack.
    #[cfg(test)]
    pub(crate) fn flags(&self, alternate: bool) -> u8 {
        self.stack(alternate).flags()
    }

    /// Whether the protocol is in force: the top entry of the screen that is up has level 1
    /// and was asked for by `front`, the group in front. Where no group is known, none equals
    /// none.
    pub(crate) fn in_force(&self, alternate: bool, front: Option<Group>) -> bool {
        let stack = self.stack(alternate);
        stack.entries[stack.top]
            .is_some_and(|entry| entry.flags & DISAMBIGUATE != 0 && entry.group == front)
    }

    fn stack(&self, alternate: bool) -> &Stack {
        if alternate {
            &self.alternate
        } else {
            &self.primary
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Keyboard, Request, SetMode};

    const SCREENS: [bool; 2] = [false, true];

    fn after(alternate: bool, requests: &[Request]) -> Keyboard {
        let mut keyboard = Keyboard::default();
        for &request in requests {
            keyboard.apply(request, alternate, None);
        }
        keyboard
    }

    fn set(flags: u8, mode: SetMode) -> Request {
        Request::Set { flags, mode }
    }

    #[test]
    fn a_push_and_a_pop_on_one_screen_leave_the_other_alone() {
        for screen in SCREENS {
            let mut keyboard = after(screen, &[Request::Push(1), Request::Push(5)]);
            assert_eq!(keyboard.flags(screen), 5);
            assert_eq!(keyboard.flags(!screen), 0);
            keyboard.apply(Request::Pop(1), screen, None);
            assert_eq!(keyboard.flags(screen), 1);
            keyboard.apply(Request::Pop(1), !screen, None);
            assert_eq!(keyboard.flags(screen), 1);
        }
    }

    #[test]
    fn popping_everything_or_more_leaves_no_flags() {
        for screen in SCREENS {
            for count in [1, 2, 8, u16::MAX] {
                let keyboard = after(screen, &[Request::Push(1), Request::Pop(count)]);
                assert_eq!(keyboard.flags(screen), 0, "{count}");
            }
            let keyboard = after(screen, &[Request::Push(1), Request::Pop(0)]);
            assert_eq!(keyboard.flags(screen), 1);
        }
    }

    #[test]
    fn set_replaces_adds_to_or_removes_from_the_top() {
        for screen in SCREENS {
            let pushed = [Request::Push(1), Request::Push(3)];
            for (mode, flags) in [
                (SetMode::Replace, 6),
                (SetMode::Add, 7),
                (SetMode::Remove, 1),
            ] {
                let mut keyboard = after(screen, &pushed);
                keyboard.apply(set(6, mode), screen, None);
                assert_eq!(keyboard.flags(screen), flags, "{mode:?}");
                keyboard.apply(Request::Pop(1), screen, None);
                assert_eq!(keyboard.flags(screen), 1, "{mode:?}");
            }
        }
    }

    #[test]
    fn set_on_an_empty_stack_makes_an_entry() {
        for screen in SCREENS {
            let keyboard = after(screen, &[set(1, SetMode::Replace)]);
            assert!(keyboard.in_force(screen, None));
        }
    }

    #[test]
    fn a_push_onto_a_full_stack_drops_the_oldest() {
        for screen in SCREENS {
            let mut keyboard = after(screen, &(1..=9).map(Request::Push).collect::<Vec<_>>());
            for flags in (2..=9).rev() {
                assert_eq!(keyboard.flags(screen), flags);
                keyboard.apply(Request::Pop(1), screen, None);
            }
            assert_eq!(keyboard.flags(screen), 0);
        }
    }

    #[test]
    fn a_reset_empties_both_screens() {
        for screen in SCREENS {
            let mut keyboard = after(screen, &[Request::Push(1)]);
            keyboard.apply(Request::Push(1), !screen, None);
            keyboard.apply(Request::Reset, screen, None);
            assert_eq!(keyboard, Keyboard::default());
        }
    }

    #[test]
    fn dropping_a_group_closes_the_gaps_it_leaves_in_a_full_stack() {
        for screen in SCREENS {
            let mut keyboard = Keyboard::default();
            // Nine pushes, so that the ring has wrapped and holds 2 to 9.
            for flags in 1..=9 {
                let group = if flags % 2 == 0 { 2 } else { 3 };
                keyboard.apply(Request::Push(flags), screen, Some(group));
            }
            keyboard.drop_groups(&[2]);
            assert_eq!(keyboard.groups(), [3]);
            for flags in [9, 7, 5, 3] {
                assert_eq!(keyboard.flags(screen), flags);
                keyboard.apply(Request::Pop(1), screen, None);
            }
            assert_eq!(keyboard.flags(screen), 0);
        }
    }

    #[test]
    fn it_is_in_force_only_with_level_1_asked_for_by_the_group_in_front() {
        for screen in SCREENS {
            let mut keyboard = Keyboard::default();
            assert!(!keyboard.in_force(screen, None));
            keyboard.apply(Request::Push(2), screen, Some(7));
            assert!(!keyboard.in_force(screen, Some(7)), "no level 1");
            keyboard.apply(Request::Push(31), screen, Some(7));
            assert!(keyboard.in_force(screen, Some(7)));
            assert!(!keyboard.in_force(screen, Some(8)));
            assert!(!keyboard.in_force(screen, None));
            assert!(!keyboard.in_force(!screen, Some(7)));
        }
    }
}
