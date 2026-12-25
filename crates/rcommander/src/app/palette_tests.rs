use super::*;
use crate::app::harness::{Harness, tree};
use rc_engine::{PanelId, user_commands::tc_names::TC_NAMES};

#[tokio::test]
async fn every_internal_name_selects_its_own_action_before_longer_names() {
    let (_root, mut h) = Harness::temp().await;
    h.app.open_palette();
    let palette = h.app.palette.as_mut().unwrap();
    let ordinary = palette.shown.clone();
    palette.set_query("cm_".into());
    assert_eq!(palette.shown.len(), TC_NAMES.len());
    for (index, &(name, row)) in TC_NAMES.iter().enumerate() {
        assert_eq!(palette.action(index), Some(Action::Internal(row)), "{name}");
    }
    for &(name, row) in TC_NAMES {
        palette.set_query(format!("  {} ", name.to_ascii_uppercase()));
        assert_eq!(palette.action(0), Some(Action::Internal(row)), "{name}");
    }
    palette.set_query("cm_exchange".into());
    assert!(palette.shown.is_empty());
    palette.set_query(String::new());
    assert_eq!(palette.shown, ordinary);
}

#[tokio::test]
async fn enter_swaps_folders_despite_reassigned_key_and_click_swaps_tabs() {
    let root = tree(&[("Left/a", ""), ("Right/b", "")]);
    let mut h = Harness::open(&root.path().join("Left"), &root.path().join("Right")).await;
    let left = PanelId::Left;
    let original = h.app.engine.tabs(left)[0].id;
    let right_path = h.app.engine.panel(PanelId::Right).path;
    h.app
        .keymap
        .assign("Ctrl+U".parse().unwrap(), "swap_with_tabs")
        .unwrap();
    h.app.open_palette();
    h.send(Message::Palette(PaletteMsg::Query("cm_swappanels".into())))
        .await;
    h.press("Enter").await;
    assert!(h.app.palette.is_none());
    assert_eq!(h.app.engine.panel(left).path, right_path);
    assert_eq!(h.app.engine.tabs(left)[0].id, original);

    h.app.open_palette();
    h.send(Message::Palette(PaletteMsg::Query(
        "cm_swappanelswithtabs".into(),
    )))
    .await;
    h.send(Message::Palette(PaletteMsg::Pick(0))).await;
    assert!(h.app.palette.is_none());
    assert_eq!(h.app.engine.tabs(PanelId::Right)[0].id, original);
}
