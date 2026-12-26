//! Terminal dialog-width method.

use super::*;

impl App {
    /// Width of the single-column form dialogs, such as the SSH host form.
    pub(crate) fn form_dialog_width(&self) -> f32 {
        self.enz_theme().sizing.dialog_width_md
    }
}
