use enzui_widgets::button::{ButtonKind, enz_button};
use enzui_widgets::combo_box::enz_combo_box;
use enzui_widgets::preferences_group::enz_preferences_group;
use iced::widget::{column, row, text, text_input};
use iced::{Element, Length, Task};

use crate::{App, Message, i18n};

pub(crate) const MAX_PROFILES: usize = 16;
pub(crate) const FIELD_LIMITS: [usize; 4] = [64, 128, 512, 1024];
pub(crate) const PROFILE_TEXT_LIMIT: usize =
    FIELD_LIMITS[0] + FIELD_LIMITS[1] + FIELD_LIMITS[2] + FIELD_LIMITS[3];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LocalProfile {
    pub(crate) name: String,
    pub(crate) font: String,
    pub(crate) directory: String,
    pub(crate) command: String,
}

impl LocalProfile {
    pub(crate) fn fields(&self) -> [&str; 4] {
        [&self.name, &self.font, &self.directory, &self.command]
    }

    pub(crate) fn valid(&self) -> bool {
        !self.name.is_empty()
            && self.name.trim() == self.name
            && self
                .fields()
                .into_iter()
                .zip(FIELD_LIMITS)
                .all(|(value, limit)| value.len() <= limit && !value.chars().any(char::is_control))
            && (self.directory.is_empty() || std::path::Path::new(&self.directory).is_absolute())
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ProfileAction {
    Select(String),
    Name(String),
    Font(String),
    Directory(String),
    Command(String),
    Save,
    Remove,
    UseDefault,
}

impl App {
    pub(crate) fn change_local_profile(&mut self, action: ProfileAction) -> Task<Message> {
        let draft = &mut self.local_profile_draft;
        match action {
            ProfileAction::Select(name) => {
                if let Some(profile) = self.settings.local_profiles.iter().find(|p| p.name == name)
                {
                    *draft = profile.clone();
                }
            }
            ProfileAction::Name(value) => draft.name = value,
            ProfileAction::Font(value) => draft.font = value,
            ProfileAction::Directory(value) => draft.directory = value,
            ProfileAction::Command(value) => draft.command = value,
            ProfileAction::Save if draft.valid() => {
                if let Some(profile) = self
                    .settings
                    .local_profiles
                    .iter_mut()
                    .find(|profile| profile.name == draft.name)
                {
                    *profile = draft.clone();
                } else if self.settings.local_profiles.len() < MAX_PROFILES {
                    self.settings.local_profiles.push(draft.clone());
                } else {
                    return Task::none();
                }
                self.settings.local_profile = Some(draft.name.clone());
                return self.apply_local_profile();
            }
            ProfileAction::Remove => {
                self.settings
                    .local_profiles
                    .retain(|p| p.name != draft.name);
                if self.settings.local_profile.as_deref() == Some(&draft.name) {
                    self.settings.local_profile = None;
                }
                *draft = LocalProfile::default();
                return self.apply_local_profile();
            }
            ProfileAction::UseDefault => {
                self.settings.local_profile = None;
                return self.apply_local_profile();
            }
            ProfileAction::Save => {}
        }
        Task::none()
    }

    fn apply_local_profile(&mut self) -> Task<Message> {
        self.resolve_terminal_family();
        for index in 0..self.sessions.len() {
            self.resize_session_ptys(index);
        }
        self.save_preferences()
    }
}

pub(crate) fn view(app: &App) -> Element<'_, Message> {
    let theme = app.enz_theme();
    let draft = &app.local_profile_draft;
    let names: Vec<_> = app
        .settings
        .local_profiles
        .iter()
        .map(|p| p.name.clone())
        .collect();
    let existing = names.contains(&draft.name);
    let profile_picker = enz_combo_box(
        i18n::label("Saved profiles"),
        names,
        existing.then(|| draft.name.clone()),
        |name| Message::LocalProfile(ProfileAction::Select(name)),
    );
    let field = |label, value, change: fn(String) -> ProfileAction| {
        column![
            text(i18n::label(label)),
            text_input(i18n::label(label), value)
                .on_input(move |value| Message::LocalProfile(change(value))),
        ]
        .spacing(theme.spacing.xs())
        .width(Length::Fill)
    };
    let active = app
        .settings
        .active_local_profile()
        .map_or(i18n::label("Default shell"), |profile| &profile.name);
    let field_invalid = !draft.name.is_empty() && !draft.valid();
    let mut fields = column![
        text(active),
        profile_picker,
        field("Profile name", &draft.name, ProfileAction::Name),
        field("Monospace font family", &draft.font, ProfileAction::Font),
        field(
            "Starting directory",
            &draft.directory,
            ProfileAction::Directory
        ),
        field("Command", &draft.command, ProfileAction::Command),
        text(i18n::label("Leave Command blank to start your shell.")),
    ]
    .spacing(theme.spacing.sm());
    if field_invalid {
        fields = fields.push(text(i18n::label(
            "Use short, single-line values and an absolute starting directory.",
        )));
    }
    let action = |label, action, kind, enabled| {
        enz_button(i18n::label(label), Message::LocalProfile(action))
            .kind(kind)
            .enabled(enabled)
            .into_element()
    };
    fields = fields.push(
        row![
            action(
                "Save and use",
                ProfileAction::Save,
                ButtonKind::Primary,
                draft.valid() && (existing || app.settings.local_profiles.len() < MAX_PROFILES),
            ),
            action(
                "Remove",
                ProfileAction::Remove,
                ButtonKind::Secondary,
                existing
            ),
            action(
                "Use default shell",
                ProfileAction::UseDefault,
                ButtonKind::Secondary,
                app.settings.local_profile.is_some(),
            ),
        ]
        .spacing(theme.spacing.xs()),
    );
    enz_preferences_group(fields)
        .title(i18n::label("Local profiles"))
        .spacing_scale(theme.spacing)
        .typography_scale(theme.typography)
        .into_element()
}

#[cfg(test)]
mod tests {
    use enzui_core::persist::Persistable;

    use super::LocalProfile;
    use crate::settings_store::AppPreferences;

    #[test]
    fn a_local_profile_round_trips_without_changing_legacy_defaults() {
        let mut state =
            AppPreferences::persist_deserialize("enzui-terminal-settings-v1\nfont_size_px\t16\n")
                .unwrap();
        assert!(state.settings.active_local_profile().is_none());
        let profile = LocalProfile {
            name: "Review".into(),
            font: "DejaVu Sans Mono".into(),
            directory: "/srv/review files".into(),
            command: "printf 'ready\u{005c}n'".into(),
        };
        state.settings.local_profiles.push(profile.clone());
        state.settings.local_profile = Some(profile.name.clone());
        let state =
            AppPreferences::persist_deserialize(&state.persist_serialize().unwrap()).unwrap();
        assert_eq!(state.settings.active_local_profile(), Some(&profile));
        assert_eq!(state.settings.font_size_px, 16);
    }
}
