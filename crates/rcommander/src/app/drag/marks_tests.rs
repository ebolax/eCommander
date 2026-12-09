use super::*;
use crate::app::{
    file_ops::FileOpsMsg,
    harness::{Harness, tree},
};
use iced::keyboard::Modifiers;

async fn click(harness: &mut Harness, panel: PanelId, name: &str, modifiers: Modifiers) {
    let pane = harness.app.pane(panel);
    let row = pane
        .entries()
        .iter()
        .position(|entry| entry.name == name)
        .unwrap()
        + usize::from(pane.has_parent_row());
    harness
        .send(Message::FileOps(FileOpsMsg::Modifiers(modifiers)))
        .await;
    harness.send(Message::Click(panel, row)).await;
}

fn selected(harness: &Harness, panel: PanelId, names: &[&str]) {
    let selection = &harness.app.pane(panel).state.selection;
    assert_eq!(selection.len(), names.len());
    for name in names {
        assert!(selection.contains(*name), "missing {name}");
    }
}

#[tokio::test]
async fn command_and_control_click_toggle_and_extend_selection_on_both_panels() {
    let root = tree(&[
        ("a.txt", "a"),
        ("b.txt", "b"),
        ("c.txt", "c"),
        ("d.txt", "d"),
    ]);
    for panel in PanelId::BOTH {
        for modifier in [
            Modifiers::LOGO,
            Modifiers::CTRL,
            Modifiers::LOGO | Modifiers::CTRL,
        ] {
            let mut harness = Harness::open(root.path(), root.path()).await;
            harness.app.set_click_clears(true);
            click(&mut harness, panel, "a.txt", modifier).await;
            click(&mut harness, panel, "d.txt", modifier).await;
            selected(&harness, panel, &["a.txt", "d.txt"]);
            assert_eq!(harness.app.drag.gesture, Gesture::Idle);
            assert!(harness.app.click_released().is_empty());

            click(&mut harness, panel, "d.txt", modifier).await;
            selected(&harness, panel, &["a.txt"]);
            click(&mut harness, panel, "b.txt", modifier | Modifiers::SHIFT).await;
            selected(&harness, panel, &["a.txt", "b.txt", "c.txt", "d.txt"]);
            assert_eq!(harness.app.drag.gesture, Gesture::Idle);

            // The parent row is never selected, including with both modifiers held.
            harness.send(Message::Click(panel, 0)).await;
            assert!(!harness.app.pane(panel).state.selection.contains(".."));
        }
    }
}

#[tokio::test]
async fn plain_click_still_arms_drag_and_shift_replaces_selection() {
    let root = tree(&[("a.txt", "a"), ("b.txt", "b"), ("c.txt", "c")]);
    let mut harness = Harness::headless(root.path()).await;
    click(&mut harness, PanelId::Left, "a.txt", Modifiers::LOGO).await;
    click(&mut harness, PanelId::Left, "c.txt", Modifiers::empty()).await;
    selected(&harness, PanelId::Left, &["a.txt"]);
    assert!(matches!(harness.app.drag.gesture, Gesture::Armed { .. }));
    click(&mut harness, PanelId::Left, "b.txt", Modifiers::SHIFT).await;
    selected(&harness, PanelId::Left, &["b.txt", "c.txt"]);
}
