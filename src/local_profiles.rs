//! Local profiles: the shell, folder, command and font a new terminal starts
//! with. Settings lists them; one is added or edited in a window over it.

use enzui_core::confirm::{ConfirmDecision, ConfirmState};
use enzui_core::modal::DismissCause;
use enzui_widgets::button::{ButtonKind, enz_button};
use enzui_widgets::confirm_dialog::{ConfirmDialogEvent, enz_confirm_dialog};
use enzui_widgets::dialog_actions::dialog_action;
use enzui_widgets::enz_text::{TextSize, TextTone, enz_text};
use enzui_widgets::modal_host::{ModalFocusLifecycle, ModalHostEvent};
use enzui_widgets::preferences_row::enz_preferences_row;
use enzui_widgets::row_card::{enz_row_card, enz_row_section};
use enzui_widgets::task_dialog::enz_task_dialog;
use enzui_widgets::text_field::enz_text_field;
use enzui_widgets::toolbar_icon::enz_toolbar_icon;
use iced::advanced::widget::{Id, operate};
use iced::widget::{Space, column};
use iced::{Element, Length, Task};

use crate::{App, Message, i18n};

pub(crate) const MAX_PROFILES: usize = 16;
pub(crate) const FIELD_LIMITS: [usize; 4] = [64, 128, 512, 1024];
pub(crate) const PROFILE_TEXT_LIMIT: usize =
    FIELD_LIMITS[0] + FIELD_LIMITS[1] + FIELD_LIMITS[2] + FIELD_LIMITS[3];

const SCOPE_KEY: &str = "terminal-local-profile";
const ROW_ID_PREFIX: &str = "terminal-local-profile-row";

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
            && self.fields().into_iter().zip(FIELD_LIMITS).all(fits)
            && (self.directory.is_empty() || std::path::Path::new(&self.directory).is_absolute())
    }

    /// What sets the profile apart, in one line.
    fn summary(&self) -> String {
        let mut parts = Vec::new();
        if !self.directory.is_empty() {
            parts.push(short_path(&self.directory));
        }
        if !self.command.trim().is_empty() {
            parts.push(i18n::format(
                i18n::localizer(),
                "Starts {command}",
                &[("command", &self.command.trim())],
            ));
        }
        if !self.font.trim().is_empty() {
            parts.push(self.font.trim().to_owned());
        }
        if parts.is_empty() {
            return i18n::label("Your usual shell").to_owned();
        }
        parts.join(" · ")
    }
}

fn fits((value, limit): (&str, usize)) -> bool {
    value.len() <= limit && !value.chars().any(char::is_control)
}

fn home() -> Option<String> {
    std::env::var("HOME")
        .ok()
        .filter(|home| home.starts_with('/') && home.len() > 1)
}

/// `path` with the home folder as `~`.
fn short_path(path: &str) -> String {
    home()
        .and_then(|home| {
            let rest = path.strip_prefix(home.trim_end_matches('/'))?;
            (rest.is_empty() || rest.starts_with('/')).then(|| format!("~{rest}"))
        })
        .unwrap_or_else(|| path.to_owned())
}

/// `path` with a leading `~` as the home folder.
fn full_path(path: &str) -> String {
    let path = path.trim();
    match (home(), path.strip_prefix('~')) {
        (Some(home), Some(rest)) if rest.is_empty() || rest.starts_with('/') => {
            format!("{}{rest}", home.trim_end_matches('/'))
        }
        _ => path.to_owned(),
    }
}

/// The profile being added or edited.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProfileEditor {
    /// The saved profile's name, or none for a new one.
    original: Option<String>,
    draft: LocalProfile,
}

impl ProfileEditor {
    /// The profile as it will be saved.
    fn result(&self) -> LocalProfile {
        LocalProfile {
            name: self.draft.name.trim().to_owned(),
            font: self.draft.font.trim().to_owned(),
            directory: full_path(&self.draft.directory),
            command: self.draft.command.trim().to_owned(),
        }
    }

    /// Whether another saved profile has this name.
    fn name_taken(&self, saved: &[LocalProfile]) -> bool {
        let name = self.draft.name.trim();
        self.original.as_deref() != Some(name) && saved.iter().any(|p| p.name == name)
    }

    fn can_save(&self, saved: &[LocalProfile]) -> bool {
        self.result().valid() && !self.name_taken(saved)
    }
}

/// What is open over the list of profiles.
pub(crate) enum ProfileWindow {
    Edit(ProfileEditor, ModalFocusLifecycle),
    Remove(String, ConfirmState, ModalFocusLifecycle),
}

#[derive(Clone, Debug)]
pub(crate) enum ProfileAction {
    /// New terminals use this profile, or the default shell.
    Use(Option<String>),
    Add,
    Edit(String),
    AskRemove(String),
    Name(String),
    Font(String),
    Directory(String),
    Command(String),
    Save,
    Close,
    Host(ModalHostEvent),
    Confirm(ConfirmDialogEvent),
}

fn button_id(what: &str, name: &str) -> Id {
    Id::from(format!("terminal-local-profile-{what}-{name}"))
}

fn add_id() -> Id {
    Id::new("terminal-local-profile-add")
}

impl App {
    pub(crate) fn change_local_profile(&mut self, action: ProfileAction) -> Task<Message> {
        match action {
            ProfileAction::Use(name) => {
                self.settings.local_profile = name;
                return self.apply_local_profile();
            }
            ProfileAction::Add => {
                if self.settings.local_profiles.len() < MAX_PROFILES {
                    return self.open_profile_editor(ProfileEditor::default(), add_id());
                }
            }
            ProfileAction::Edit(name) => {
                if let Some(profile) = self.settings.local_profiles.iter().find(|p| p.name == name)
                {
                    let mut draft = profile.clone();
                    draft.directory = short_path(&draft.directory);
                    let invoker = button_id("edit", &name);
                    let original = Some(name);
                    return self.open_profile_editor(ProfileEditor { original, draft }, invoker);
                }
            }
            ProfileAction::AskRemove(name) => {
                let invoker = button_id("remove", &name);
                let (focus, operation) =
                    ModalFocusLifecycle::open::<Message>(SCOPE_KEY, Some(invoker));
                self.profile_window =
                    Some(ProfileWindow::Remove(name, ConfirmState::new(None), focus));
                return operate(operation);
            }
            ProfileAction::Name(value) => self.edit_profile(|draft| draft.name = value),
            ProfileAction::Font(value) => self.edit_profile(|draft| draft.font = value),
            ProfileAction::Directory(value) => self.edit_profile(|draft| draft.directory = value),
            ProfileAction::Command(value) => self.edit_profile(|draft| draft.command = value),
            ProfileAction::Save => return self.save_profile(),
            ProfileAction::Close => {
                return self.change_local_profile(ProfileAction::Host(ModalHostEvent::Dismissed(
                    DismissCause::CancelAction,
                )));
            }
            ProfileAction::Host(event) => {
                if let Some(ProfileWindow::Edit(_, focus)) = &self.profile_window {
                    let outcome = focus.reduce::<Message>(event);
                    if outcome.dismissed().is_some() {
                        self.profile_window = None;
                    }
                    return outcome.into_task();
                }
            }
            ProfileAction::Confirm(ConfirmDialogEvent::Resolved(cause)) => {
                if let Some(ProfileWindow::Remove(name, _, focus)) = self.profile_window.take() {
                    if !ConfirmDecision::from_cause(cause).is_confirmed() {
                        return focus
                            .reduce::<Message>(ModalHostEvent::Dismissed(cause))
                            .into_task();
                    }
                    self.settings.local_profiles.retain(|p| p.name != name);
                    if self.settings.local_profile.as_deref() == Some(&name) {
                        self.settings.local_profile = None;
                    }
                    return self.apply_local_profile();
                }
            }
            ProfileAction::Confirm(event) => {
                if let Some(ProfileWindow::Remove(_, _, focus)) = &self.profile_window
                    && let Some(operation) =
                        event.scoped_focus_operation::<Message>(focus.scope().clone())
                {
                    return operate(operation);
                }
            }
        }
        Task::none()
    }

    fn open_profile_editor(&mut self, editor: ProfileEditor, invoker: Id) -> Task<Message> {
        let (focus, operation) = ModalFocusLifecycle::open_at::<Message>(
            SCOPE_KEY,
            Some(invoker),
            Id::new("terminal-local-profile-name"),
        );
        self.profile_window = Some(ProfileWindow::Edit(editor, focus));
        operate(operation)
    }

    fn edit_profile(&mut self, change: impl FnOnce(&mut LocalProfile)) {
        if let Some(ProfileWindow::Edit(editor, _)) = &mut self.profile_window {
            change(&mut editor.draft);
        }
    }

    fn save_profile(&mut self) -> Task<Message> {
        let Some(ProfileWindow::Edit(editor, _)) = &self.profile_window else {
            return Task::none();
        };
        if !editor.can_save(&self.settings.local_profiles) {
            return Task::none();
        }
        let profile = editor.result();
        let original = editor.original.clone();
        let close = self.change_local_profile(ProfileAction::Close);
        let saved = &mut self.settings.local_profiles;
        match original.and_then(|name| saved.iter_mut().find(|p| p.name == name)) {
            Some(existing) => {
                if self.settings.local_profile.as_ref() == Some(&existing.name) {
                    self.settings.local_profile = Some(profile.name.clone());
                }
                *existing = profile;
            }
            None => saved.push(profile),
        }
        Task::batch([close, self.apply_local_profile()])
    }

    fn apply_local_profile(&mut self) -> Task<Message> {
        self.resolve_terminal_family();
        for index in 0..self.sessions.len() {
            self.resize_session_ptys(index);
        }
        self.save_preferences()
    }

    /// The window over the list of profiles, when one is open.
    pub(crate) fn profile_window_layer(&self) -> Option<Element<'_, Message>> {
        let base = || Space::new().width(Length::Fill).height(Length::Fill);
        match self.profile_window.as_ref()? {
            ProfileWindow::Edit(editor, focus) => Some(
                editor_dialog(editor, &self.settings.local_profiles)
                    .into_host(base(), |event| {
                        Message::LocalProfile(ProfileAction::Host(event))
                    })
                    .scoped_to(focus)
                    .into(),
            ),
            ProfileWindow::Remove(name, state, focus) => {
                let title = i18n::format(i18n::localizer(), "Remove {name}?", &[("name", name)]);
                Some(
                    enz_confirm_dialog(
                        title,
                        i18n::label("Open terminals keep running."),
                        state,
                        |event| Message::LocalProfile(ProfileAction::Confirm(event)),
                    )
                    .confirm_label(i18n::label("Remove"))
                    .cancel_label(i18n::label("Cancel"))
                    .destructive(true)
                    .into_scoped_host(base(), focus.scope().clone()),
                )
            }
        }
    }
}

/// The Local profiles page: which profile new terminals open with.
pub(crate) fn view(app: &App) -> Element<'_, Message> {
    let saved = &app.settings.local_profiles;
    let chosen = app.settings.active_local_profile().map(|p| p.name.as_str());
    let default = enz_preferences_row(i18n::label("Default shell"))
        .subtitle(i18n::label("Your usual shell"))
        .id_prefix(ROW_ID_PREFIX)
        .radio(
            chosen.is_none(),
            Message::LocalProfile(ProfileAction::Use(None)),
        )
        .into_element();
    let rows = saved.iter().map(|profile| {
        let button = |icon, what, source, action: fn(String) -> ProfileAction| {
            let label = i18n::format(i18n::localizer(), source, &[("name", &profile.name)]);
            enz_toolbar_icon(icon, Message::LocalProfile(action(profile.name.clone())))
                .aria_label(label.clone())
                .tooltip(label)
                .id(button_id(what, &profile.name))
        };
        enz_preferences_row(profile.name.as_str())
            .subtitle(profile.summary())
            .subtitle_wrap(false)
            .id(button_id("use", &profile.name))
            .radio(
                chosen == Some(&profile.name),
                Message::LocalProfile(ProfileAction::Use(Some(profile.name.clone()))),
            )
            .suffix(button("pencil", "edit", "Edit {name}", ProfileAction::Edit))
            .suffix(button(
                "trash-2",
                "remove",
                "Remove {name}",
                ProfileAction::AskRemove,
            ))
            .into_element()
    });
    let mut add = enz_row_section(
        enz_button(
            i18n::label("Add profile…"),
            Message::LocalProfile(ProfileAction::Add),
        )
        .kind(ButtonKind::Secondary)
        .icon("plus")
        .enabled(saved.len() < MAX_PROFILES)
        .id(add_id()),
    );
    if saved.len() >= MAX_PROFILES {
        add = add.note(i18n::label("Remove a profile to add another."));
    }
    column![
        enz_text(i18n::label("New terminals open with the selected profile."))
            .size(TextSize::Callout)
            .tone(TextTone::Muted),
        enz_row_card(std::iter::once(default).chain(rows).enumerate()),
        add,
    ]
    .spacing(12)
    .width(Length::Fill)
    .into()
}

/// The window that adds or edits a profile.
fn editor_dialog<'a>(
    editor: &'a ProfileEditor,
    saved: &[LocalProfile],
) -> enzui_widgets::task_dialog::EnzTaskDialog<'a, Message> {
    let draft = &editor.draft;
    let result = editor.result();
    let field = |label, id, hint, value: &'a str, change: fn(String) -> ProfileAction| {
        enz_text_field(i18n::label(label), i18n::label(hint), value, move |value| {
            Message::LocalProfile(change(value))
        })
        .id(Id::new(id))
        .on_submit(Message::LocalProfile(ProfileAction::Save))
    };
    let mut name = field(
        "Name",
        "terminal-local-profile-name",
        "",
        &draft.name,
        ProfileAction::Name,
    );
    let mut folder = field(
        "Folder",
        "terminal-local-profile-folder",
        "The current folder",
        &draft.directory,
        ProfileAction::Directory,
    );
    let mut command = field(
        "Command",
        "terminal-local-profile-command",
        "Your usual shell",
        &draft.command,
        ProfileAction::Command,
    );
    let mut font = field(
        "Font",
        "terminal-local-profile-font",
        "Same as the desktop",
        &draft.font,
        ProfileAction::Font,
    );
    let too_long = i18n::label("This is too long.");
    let [name_fits, font_fits, folder_fits, command_fits] = {
        let mut fields = result.fields().into_iter().zip(FIELD_LIMITS).map(fits);
        std::array::from_fn(|_| fields.next().unwrap_or(true))
    };
    if !name_fits {
        name = name.error(too_long);
    } else if editor.name_taken(saved) {
        name = name.error(i18n::label("Another profile has this name."));
    }
    if !folder_fits {
        folder = folder.error(too_long);
    } else if !result.directory.is_empty() && !result.directory.starts_with('/') {
        folder = folder.error(i18n::label("Start with / or ~/."));
    }
    if !command_fits {
        command = command.error(too_long);
    }
    font = if font_fits {
        font.description(i18n::label(
            "Every terminal uses it while the profile is selected.",
        ))
    } else {
        font.error(too_long)
    };
    let title = if editor.original.is_some() {
        i18n::label("Edit profile")
    } else {
        i18n::label("New profile")
    };
    enz_task_dialog(title)
        .content(
            column![name, folder, command, font]
                .spacing(12)
                .width(Length::Fill),
        )
        .action(
            dialog_action(
                i18n::label("Cancel"),
                Message::LocalProfile(ProfileAction::Close),
            )
            .kind(ButtonKind::Quiet),
        )
        .action(
            dialog_action(
                i18n::label("Save"),
                Message::LocalProfile(ProfileAction::Save),
            )
            .kind(ButtonKind::Accent)
            .enabled(editor.can_save(saved)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renaming_the_selected_profile_keeps_it_selected() {
        let mut app = App::session_fixture();
        let act = |app: &mut App, action| {
            let _ = app.change_local_profile(action);
        };
        act(&mut app, ProfileAction::Add);
        act(&mut app, ProfileAction::Name(" Work ".into()));
        act(&mut app, ProfileAction::Save);
        act(&mut app, ProfileAction::Use(Some("Work".into())));

        act(&mut app, ProfileAction::Add);
        act(&mut app, ProfileAction::Name("Work".into()));
        act(&mut app, ProfileAction::Save);
        assert_eq!(app.settings.local_profiles.len(), 1, "names stay unique");
        act(&mut app, ProfileAction::Close);

        act(&mut app, ProfileAction::Edit("Work".into()));
        act(&mut app, ProfileAction::Name("Projects".into()));
        act(&mut app, ProfileAction::Save);
        let selected = app.settings.active_local_profile();
        assert_eq!(selected.map(|p| p.name.as_str()), Some("Projects"));
    }
}
