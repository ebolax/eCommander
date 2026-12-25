use super::*;
use crate::app::harness::Harness;

#[tokio::test]
async fn apply_keeps_the_filtered_workspace_open_until_enter() {
    let (_root, mut h) = Harness::temp().await;
    let mut window = WorkspaceWindow {
        filter: "dev".into(),
        ..Default::default()
    };
    window.refresh(&[fixtures::workspace(1, "Development", false)]);
    h.app.workspaces = Some(window);

    let effects = h.app.on_workspaces(WsMsg::Apply { close: false });
    assert!(matches!(effects.as_slice(), [Effect::Task(_)]));
    let window = h.app.workspaces.as_ref().unwrap();
    assert_eq!(window.filter, "dev");
    assert_eq!(window.cursor, Some(1));
    assert_eq!(window.form.as_ref().unwrap().id, 1);

    h.press("Enter").await;
    assert!(h.app.workspaces.is_none());
}

#[tokio::test]
async fn save_closes_without_applying_only_after_success() {
    let (_root, mut h) = Harness::temp().await;
    let mut window = WorkspaceWindow::default();
    window.refresh(&[fixtures::workspace(1, "Development", false)]);
    h.app.workspaces = Some(window);
    h.app
        .on_workspaces(WsMsg::Form(FormMsg::Name("Edited".into())));

    let save = WsMsg::Save { close: true };
    let then = Then::Saved { close: true };
    let effects = h.app.on_workspaces(save);
    assert!(matches!(effects.as_slice(), [Effect::Task(_)]));
    assert!(h.app.workspaces.as_ref().unwrap().busy);

    h.app
        .on_workspaces(WsMsg::Answer(then, Box::new(Err("database_error"))));
    let window = h.app.workspaces.as_ref().unwrap();
    assert!(!window.busy);
    assert_eq!(window.form.as_ref().unwrap().name, "Edited");

    h.app.on_workspaces(WsMsg::Save { close: true });
    let done = Outcome::Workspaces(Box::new(rc_engine::workspaces::WorkspacesOutcome::Done {}));
    let effects = h.app.on_workspaces(WsMsg::Answer(then, Box::new(Ok(done))));
    assert!(effects.is_empty());
    assert!(h.app.workspaces.is_none());
}
