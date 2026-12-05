use rc_engine::{BarPlace, ButtonBar, PanelId};

use crate::app::{
    Message,
    button_bar::{BbMsg, MenuMsg},
    harness::{Harness, tree},
    palette::{PaletteMsg, menu_bar::MenuBarMsg},
};

#[tokio::test]
async fn group_buttons_match_mark_menu_and_apply_only_the_entered_mask() {
    let root = tree(&[("one.txt", "one"), ("two.log", "two")]);
    for (row, index, deselect) in [
        ("panel.select_by_mask", 8, false),
        ("panel.deselect_by_mask", 9, true),
    ] {
        for overflow in [false, true] {
            let mut harness = Harness::open(root.path(), root.path()).await;
            harness.app.button_bar.bars = vec![ButtonBar {
                id: 1,
                name: "Default".into(),
                spec: rc_engine::button_bars::default_spec(),
            }];
            if deselect {
                harness
                    .send(Message::Key("Meta+A".parse().expect("chord")))
                    .await;
            }
            let before = harness.app.pane(PanelId::Left).state.selection.clone();
            harness
                .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                    row.into(),
                ))))
                .await;
            let menu_prompt = harness.app.prompt.take().expect("Mark menu prompt");
            if overflow {
                harness
                    .send(Message::ButtonBar(BbMsg::More(BarPlace::Horizontal, 6)))
                    .await;
                harness
                    .send(Message::ButtonBar(BbMsg::Menu(MenuMsg::Pick(index))))
                    .await;
            } else {
                harness
                    .send(Message::ButtonBar(BbMsg::Press(
                        BarPlace::Horizontal,
                        index,
                    )))
                    .await;
            }
            assert_eq!(harness.app.prompt.as_ref(), Some(&menu_prompt));
            assert_eq!(harness.app.pane(PanelId::Left).state.selection, before);
            harness.send(Message::PromptInput("*.txt".into())).await;
            harness.send(Message::PromptSubmit).await;
            let selected = &harness.app.pane(PanelId::Left).state.selection;
            assert_eq!(selected.contains("one.txt"), !deselect);
            assert_eq!(selected.contains("two.log"), deselect);
            assert_eq!(selected.len(), 1);
        }
    }
}
