//! Terminal reducer batch 16: sidebar and focus arms.

use super::*;

impl App {
    pub(crate) fn reduce16_dismiss_sidebar_0(&mut self) -> Task<Message> {
        self.nav_split.dismiss_overlay();
        self.resize_active_pty();

        Task::none()
    }
    pub(crate) fn reduce16_sidebar_state_1(&mut self, next: NavSplitState) -> Task<Message> {
        let previous = self.nav_split.preference;
        self.nav_split = next;
        self.finish_sidebar_change(previous)
    }
    pub(crate) fn reduce16_toggle_sidebar_2(&mut self) -> Task<Message> {
        let previous = self.nav_split.preference;
        self.toggle_sidebar();
        self.finish_sidebar_change(previous)
    }
    fn finish_sidebar_change(
        &mut self,
        previous: enzui_widgets::nav_split::SidebarPreference,
    ) -> Task<Message> {
        use enzui_widgets::nav_split::{SidebarPreference, SidebarPresentation};
        let changed = previous != self.nav_split.preference;
        if changed
            && previous == SidebarPreference::Hidden
            && self.effective_presentation() == SidebarPresentation::Overlay
        {
            self.nav_split.overlay_open = true;
        }
        self.resize_active_pty();
        if !changed {
            return Task::none();
        }
        self.settings.sidebar_shown = self.nav_split.preference == SidebarPreference::Shown;
        self.save_preferences()
    }
    pub(crate) fn reduce16_focus_pane_dir_3(
        &mut self,
        dir: pane_layout::FocusDir,
    ) -> Task<Message> {
        // Geometric, not tree-order: the pane the user sees to the
        // left is the one that takes focus.
        if let Some(session) = self.sessions.get_mut(self.active)
            && let Some(current) = session.panes.get(session.active_pane)
            && let Some(next_id) = pane_layout::focus_direction(&session.layout, &current.id, dir)
            && let Some(idx) = session.panes.iter().position(|p| p.id == next_id)
        {
            session.active_pane = idx;
            self.resize_active_pty();
        }

        Task::none()
    }
}
