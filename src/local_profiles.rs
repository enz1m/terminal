use enzui_widgets::button::{ButtonKind, enz_button};
use enzui_widgets::combo_box::enz_combo_box;
use enzui_widgets::enz_text::{TextSize, TextTone, enz_text};
use enzui_widgets::preferences_row::enz_preferences_row;
use enzui_widgets::row_card::{enz_row_card, enz_row_page};
use enzui_widgets::text_field::enz_text_field;
use iced::widget::{column, container, row};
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

/// The Local profiles page: the saved profiles, and one profile's fields.
pub(crate) fn view(app: &App) -> Element<'_, Message> {
    let draft = &app.local_profile_draft;
    let names: Vec<_> = app
        .settings
        .local_profiles
        .iter()
        .map(|p| p.name.clone())
        .collect();
    let existing = names.contains(&draft.name);
    let active = app
        .settings
        .active_local_profile()
        .map_or(i18n::label("Default shell"), |profile| &profile.name);
    let use_default = enz_button(
        i18n::label("Use default shell"),
        Message::LocalProfile(ProfileAction::UseDefault),
    )
    .kind(ButtonKind::Secondary)
    .enabled(app.settings.local_profile.is_some());
    let picker = enz_combo_box("", names, existing.then(|| draft.name.clone()), |name| {
        Message::LocalProfile(ProfileAction::Select(name))
    })
    .aria_label(i18n::label("Saved profiles"))
    .size(enzui_widgets::text_field::TextFieldSize::Sm)
    .enabled(!app.settings.local_profiles.is_empty());
    let saved = enz_row_card([
        (
            0,
            enz_preferences_row(active)
                .icon("square-terminal")
                .control(use_default)
                .into_element(),
        ),
        (
            1,
            enz_preferences_row(i18n::label("Saved profiles"))
                .icon("bookmark")
                .control(picker)
                .into_element(),
        ),
    ]);

    let field = |label, value, change: fn(String) -> ProfileAction| {
        enz_text_field(i18n::label(label), "", value, move |value| {
            Message::LocalProfile(change(value))
        })
        .id_prefix(format!("terminal-local-profile-{label}"))
    };
    let invalid = !draft.name.is_empty() && !draft.valid();
    let mut fields = column![
        field("Profile name", &draft.name, ProfileAction::Name),
        field("Monospace font family", &draft.font, ProfileAction::Font),
        field(
            "Starting directory",
            &draft.directory,
            ProfileAction::Directory
        ),
        field("Command", &draft.command, ProfileAction::Command)
            .description(i18n::label("Leave Command blank to start your shell.")),
    ]
    .spacing(12)
    .width(Length::Fill);
    if invalid {
        fields = fields.push(
            enz_text(i18n::label(
                "Use short, single-line values and an absolute starting directory.",
            ))
            .size(TextSize::Caption)
            .tone(TextTone::Danger),
        );
    }
    let action = |label, action, kind, enabled| {
        enz_button(i18n::label(label), Message::LocalProfile(action))
            .kind(kind)
            .enabled(enabled)
            .into_element()
    };
    let form = enz_row_card([(0, container(fields).padding([8, 12]).into())]);
    let actions = row![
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
    ]
    .spacing(8);
    enz_row_page([saved, column![form, actions].spacing(12).into()])
}
