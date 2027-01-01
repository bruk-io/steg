//! What the server tells each pane of what the windows have said: whether it has the keyboard
//! (`trust-full-screen-programs` R11), and what colours to answer with (R14, R15). Worked out
//! from the tree, and sent to a pane's worker only when the answer changes.

use super::State;

/// Tells every pane whose answer has changed since it was last told. Cheap, and safe to call
/// after anything that could have changed the tree.
pub(super) fn tell_panes(state: &mut State) {
    let State {
        tree,
        panes,
        told_keyboard,
        told_theme_colours,
        ..
    } = state;
    told_keyboard.retain(|pane, _| panes.contains_key(pane));
    told_theme_colours.retain(|pane, _| panes.contains_key(pane));
    for (&pane, handle) in panes.iter() {
        let told = told_keyboard.get(&pane).copied();
        // A pane once told that has gone where no window has said anything does not have it.
        let has = tree.pane_has_keyboard(pane).or(told.map(|_| false));
        if let Some(has) = has
            && told != Some(has)
        {
            handle.set_keyboard(has);
            told_keyboard.insert(pane, has);
        }
        if let Some(colours) = tree.pane_theme_colours(pane)
            && told_theme_colours.get(&pane) != Some(&colours)
        {
            handle.set_theme_colours(colours);
            told_theme_colours.insert(pane, colours);
        }
    }
}
