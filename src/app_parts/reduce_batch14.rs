//! Terminal reducer batch 14: context-menu arms.

use super::*;

impl App {
    pub(crate) fn reduce14_open_context_menu_0(
        &mut self,
        id: String,
        at: iced::Point,
    ) -> Task<Message> {
        // Refuse a context menu for a closed session or a model without focusable rows.
        let menu = self
            .sessions
            .iter()
            .position(|s| s.id == id)
            .map(|index| {
                (
                    index,
                    self.sessions[index].pinned,
                    context_menu::row_context(self, index),
                )
            })
            .and_then(|(_, pinned, ctx)| {
                let rows = context_menu::menu_model_in(pinned, ctx);
                context_menu::OpenContextMenu::new(id.clone(), at, rows)
            });
        self.context_menu = menu;

        Task::none()
    }
    pub(crate) fn reduce14_context_menu_event_1(
        &mut self,
        event: enzui_widgets::context_menu_host::ContextMenuEvent,
    ) -> Task<Message> {
        use enzui_widgets::context_menu_host::apply_event_restoring;
        let Some(open) = self.context_menu.as_mut() else {
            return Task::none();
        };
        let id = open.session.clone();
        let update = apply_event_restoring::<Message>(&mut open.model, &mut open.state, &event);
        let fired = update.activated().cloned();
        // Drop the closed menu model so reopening cannot reuse a stale highlight.
        if !self
            .context_menu
            .as_ref()
            .is_some_and(|m| m.state.is_open())
        {
            self.context_menu = None;
        }
        // Resolve the fired id against the session's LIVE position,
        // then re-dispatch through the existing typed arm, so a
        // context-menu `Close tab` and the toolbar's still run one
        // reducer body.
        let resolved = fired.as_ref().and_then(|entry| {
            let index = self.sessions.iter().position(|s| s.id == id)?;
            context_menu::row_for_id(context_menu::row_context(self, index), entry)
        });
        if let Some(row) = resolved {
            let task = self.update(Message::ContextRowActivated(id, row));
            return update.finish(task);
        }
        update.finish(Task::none())
    }
    pub(crate) fn reduce14_context_row_activated_2(
        &mut self,
        id: String,
        row: context_menu::RowKind,
    ) -> Task<Message> {
        self.context_menu = None;
        // Detach uses the same window-opening task as the other entry points.
        if row == context_menu::RowKind::ToggleDetach {
            let detached = self
                .sessions
                .iter()
                .find(|s| s.id == id)
                .map(|s| s.detached);
            if detached.is_some() {
                return self.toggle_session_detached(&id);
            }
            return Task::none();
        }
        if let Some(target) = self.apply_context_row(&id, row) {
            return restore_session_row_focus_task(target);
        }

        Task::none()
    }
}
