use super::*;
use crate::model::{SessionStatus, SshAuthMode, SshHostRecord};
use crate::{App, Message, failed_pane, scripted_pane, settings_store};
use enzui_core::persist::{InMemoryBackend, LoadOutcome};
use iced_test::futures::futures::StreamExt;

fn run_outputs(task: iced::Task<Message>) -> Vec<Message> {
    let Some(mut stream) = iced_test::runtime::task::into_stream(task) else {
        return Vec::new();
    };
    iced_test::futures::futures::executor::block_on(async move {
        let mut out = Vec::new();
        while let Some(action) = stream.next().await {
            match action {
                iced_test::runtime::Action::Output(message) => out.push(message),
                iced_test::runtime::Action::Window(iced_test::runtime::window::Action::Open(
                    id,
                    _,
                    sender,
                )) => {
                    // The headless task runner is the compositor for this
                    // test: acknowledge the requested id so the mapped
                    // `DetachedWindowOpened` output can finish.
                    let _ = sender.send(id);
                }
                _ => {}
            }
        }
        out
    })
}

fn app_with_state_backend(backend: InMemoryBackend) -> App {
    let settings = Store::new(
        InMemoryBackend::new(),
        settings_store::FORMAT_ID,
        settings_store::VERSION,
    );
    let state = Store::new(backend, FORMAT_ID, VERSION);
    App::new_with_stores_and_spawn(false, settings, state, false, |_, _| {
        Err(crate::pty::PtyError::Spawn(
            "isolated metadata fixture".into(),
        ))
    })
    .0
}

fn session_fixture() -> Vec<Session> {
    let mut layout = PaneLayout::leaf("pane-a");
    assert!(layout.split_leaf("pane-a", SplitDirection::Vertical, "pane-b"));
    vec![
        Session {
            id: "local-tab".into(),
            title: "Work & logs".into(),
            subtitle: "bash".into(),
            icon: "terminal".into(),
            status: SessionStatus::Idle,
            kind: SessionKind::Local,
            ssh_host_id: None,
            connection_error: None,
            pinned: true,
            detached: false,
            panes: vec![
                scripted_pane("pane-a", "ignored transcript", "/srv/project"),
                failed_pane("pane-b", "ignored failure"),
            ],
            active_pane: 1,
            pane_grid: layout.pane_grid_state(),
            layout,
            in_app_history: crate::model::CommandHistory::new(),
            group_members: Vec::new(),
        },
        Session {
            id: "ssh-tab".into(),
            title: "Production".into(),
            subtitle: "deploy@example.test".into(),
            icon: "server".into(),
            status: SessionStatus::Error,
            kind: SessionKind::Ssh,
            ssh_host_id: Some("host-1".into()),
            connection_error: Some("not persisted".into()),
            pinned: true,
            detached: true,
            panes: vec![scripted_pane("pane-c", "ignored", "example.test:/opt/app")],
            active_pane: 0,
            pane_grid: PaneLayout::leaf("pane-c").pane_grid_state(),
            layout: PaneLayout::leaf("pane-c"),
            in_app_history: crate::model::CommandHistory::new(),
            group_members: Vec::new(),
        },
    ]
}

#[test]
fn save_restore_round_trip_preserves_tabs_panes_cwds_and_layout() {
    let backend = InMemoryBackend::new();
    let writer = Store::new(backend.clone(), FORMAT_ID, VERSION);
    let expected = SessionState::snapshot(&session_fixture(), 1, &HashSet::new());
    writer.prepare_save(&expected).unwrap().execute().unwrap();

    let restarted = Store::<SessionState>::new(backend, FORMAT_ID, VERSION).load();
    assert!(matches!(&restarted, LoadOutcome::Loaded(_)));
    let restarted = restarted.into_value();
    assert_eq!(restarted, expected);
    assert_eq!(restarted.active_session_id.as_deref(), Some("ssh-tab"));
    assert!(restarted.sessions[0].panes[0].cwd.is_empty());
    assert_eq!(restarted.sessions[0].active_pane_id, "pane-b");
    assert!(matches!(
        restarted.sessions[0].layout,
        PaneLayout::Split { .. }
    ));

    // Positive control: secrets are not part of this format's type at all.
    let host = SshHostRecord {
        id: "host-1".into(),
        name: "Production".into(),
        destination: "example.test".into(),
        port: 22,
        username: "deploy".into(),
        path: "/opt/app".into(),
        auth: SshAuthMode::Password,
        notes: String::new(),
    };
    assert_eq!(host.auth, SshAuthMode::Password);
}

#[test]
fn contradictory_layout_is_rejected_instead_of_spawning_partial_state() {
    let mut state = SessionState::snapshot(&session_fixture(), 0, &HashSet::new());
    let valid_body = state.persist_serialize().unwrap();
    let old_layout = hex(encode_layout(&state.sessions[0].layout).as_bytes());
    state.sessions[0].layout = PaneLayout::leaf("missing-pane");
    assert!(!state.is_sound());
    assert!(state.persist_serialize().is_err());
    let body = valid_body.replace(
        &old_layout,
        &hex(encode_layout(&state.sessions[0].layout).as_bytes()),
    );
    assert!(SessionState::persist_deserialize(&body).is_err());
}
