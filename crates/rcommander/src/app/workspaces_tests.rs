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
