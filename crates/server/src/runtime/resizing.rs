//! `pane.resize`: the one request that changes only the ratios of a tab's layout, and so the
//! one with an event of its own to say so.

use std::time::Instant;

use steg_kernel::Moment;
use steg_sdk::{Description, Request, Response, TreeEvent};

use super::tree::session_owning_tab;
use super::{Runtime, State, broadcast, reapply_every_sized_tab};
use crate::dispatch::{self, Context};

impl Runtime {
    /// Resizes, then tells every subscriber the tab's layout, whole, if the border moved. One
    /// already at its limit, or asked to move by nothing, says nothing.
    pub(super) fn resize_and_dispatch(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
    ) -> Response {
        let mut guard = self.lock();
        let state: &mut State = &mut guard;
        let before = dispatch::target_pane(&state.tree, context, request)
            .ok()
            .and_then(|pane| state.tree.tab_of_pane(pane))
            .and_then(|tab| Some((tab, state.tree.tab_layout(tab).ok()?.clone())));
        let now = Moment::new(Instant::now().duration_since(state.clock_origin));
        let response = dispatch::dispatch(
            &mut state.tree,
            &mut state.settings,
            description,
            context,
            request,
            now,
        );
        if let (Response::Ok(_), Some((tab, before))) = (&response, before)
            && let Ok(layout) = state.tree.tab_layout(tab).cloned()
            && layout != before
        {
            reapply_every_sized_tab(state);
            let session = session_owning_tab(&state.tree, tab);
            broadcast(state, &TreeEvent::TabLayoutChanged { tab, layout }, session);
        }
        response
    }
}
