use super::*;
use crate::app::{
    Message,
    harness::{Harness, tree},
};

#[tokio::test]
async fn administrator_lifecycle_reports_failure_success_and_cancellation_as_transient_status() {
    let root = tree(&[]);
    let mut harness = Harness::headless(root.path()).await;
    for (event, expected) in [
        (
            EngineEvent::RunAsAdminPending,
            "Administrator authorization requested.",
        ),
        (
            EngineEvent::RunAsAdminFinished { code: 42 },
            "Command with root privileges failed (error 42).",
        ),
        (
            EngineEvent::RunAsAdminFinished { code: 0 },
            "Command completed successfully with root privileges.",
        ),
        (
            EngineEvent::RunAsAdminCancelled,
            "Administrator authorization was cancelled; nothing was started.",
        ),
    ] {
        harness.send(Message::Engine(event)).await;
        assert_eq!(harness.app.info.as_deref(), Some(expected));
        assert!(harness.app.info_deadline.is_some());
    }
}

#[tokio::test]
async fn selecting_a_folder_tab_requests_focus_for_its_existing_terminal() {
    use crate::app::tabs::TabsMessage;
    use rc_engine::{Command, OpenTabRequest};

    let root = tree(&[("Downloads/a", ""), ("Photos/b", "")]);
    let mut h = Harness::open(&root.path().join("Downloads"), root.path()).await;
    let panel = PanelId::Left;
    let downloads = h.app.engine.tabs(panel)[0].id;
    h.app
        .engine
        .dispatch(Command::ToggleTerminal { panel: Some(panel) })
        .await
        .unwrap();
    h.settle().await;
    let session = h.app.shown_terminal(panel).unwrap();
    // Create the widget once. Switching back must request focus even if it is cached.
    drop(h.app.show_terminal(panel));
    h.app
        .engine
        .dispatch(Command::OpenTab(OpenTabRequest {
            panel: Some(panel),
            path: Some("../Photos".into()),
            cursor: false,
            other: false,
        }))
        .await
        .unwrap();
    h.settle().await;
    assert!(h.app.shown_terminal(panel).is_none());
    h.terminals_shown.clear();
    h.send(Message::Tabs(TabsMessage::Select(panel, downloads)))
        .await;
    assert_eq!(h.app.shown_terminal(panel), Some(session));
    assert!(h.terminals_shown.contains(&panel));
    h.app
        .engine
        .dispatch(Command::CloseTerminal { terminal: session })
        .await
        .unwrap();
}
