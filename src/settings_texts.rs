//! Terminal settings-dialog strings and row builder.

use crate::{App, Message};
use enzui_widgets::preferences_row::enz_preferences_row;
use iced::Element;

// Deleting a saved SSH host goes through this confirmation dialog.
pub(crate) const CONFIRM_DELETE_SSH_TITLE: &str = "Delete SSH host?";
pub(crate) const CONFIRM_DELETE_SSH_BODY: &str =
    "This removes the saved connection. This cannot be undone.";

/// Settings-row titles. Cursor style is a live combo whose value is consumed
/// by `grid_view::terminal_grid`.
///
/// The fourth entry, `"Background"`, is gone with the Dark/Darker/Black
/// preset row it labelled.
pub(crate) const SETTINGS_ROWS: [&str; 3] = ["Color scheme", "Font size", "Cursor style"];

/// The accessible name of the informational font-family row that
/// this file used to render. The absence gate
/// `the_font_family_row_is_absent_from_the_rendered_tree` asserts NO row
/// with this name reaches the AT tree.
#[cfg(test)]
pub(crate) const REMOVED_FONT_FAMILY_ROW_TITLE: &str = "Font family (informational)";

/// A settings row that shows its current value and opens a menu of choices.
/// `title` also identifies the row's menu.
pub(crate) fn settings_menu_row<'a>(
    app: &App,
    title: &'static str,
    icon: &'static str,
    current: &'static str,
    choices: Vec<(String, Message)>,
) -> Element<'a, Message> {
    enz_preferences_row(crate::i18n::label(title))
        .icon(icon)
        .value_menu(
            current,
            app.settings_menu == Some(title),
            Message::SettingsMenu(Some(title)),
            Message::SettingsMenu(None),
            choices,
        )
        .into_element()
}
