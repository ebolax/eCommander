use super::InlineRename;
use crate::app::{
    Message,
    file_ops::FileOpsMsg,
    harness::{Harness, tree},
    palette::{PaletteMsg, menu_bar::MenuBarMsg},
};
use rc_engine::PanelId;

#[tokio::test]
async fn inline_rename_cycles_full_name_stem_and_extension_from_every_entry_point() {
    let root = tree(&[("rapor.tar.gz", "text")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness.press("ArrowDown").await;
    harness
        .app
        .keymap
        .assign("Meta+Shift+F12".parse().unwrap(), "rename")
        .unwrap();
    for (action, expected) in [
        ("menu", (0, 12)),
        ("menu", (0, 9)),
        ("key", (10, 12)),
        ("captured", (0, 12)),
        ("custom", (0, 9)),
        ("menu", (10, 12)),
        ("menu", (0, 12)),
    ] {
        match action {
            "menu" => {
                harness
                    .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                        "rename".into(),
                    ))))
                    .await
            }
            "key" => harness.press("Shift+F6").await,
            "captured" => {
                harness
                    .send(Message::KeyCaptured("Shift+F6".parse().unwrap()))
                    .await
            }
            _ => {
                harness
                    .send(Message::KeyCaptured("Meta+Shift+F12".parse().unwrap()))
                    .await
            }
        }
        let rename = harness
            .app
            .file_ops
            .rename
            .as_ref()
            .expect("rename stays open");
        assert_eq!(rename.selected, expected, "{action}");
        assert_eq!(rename.text, "rapor.tar.gz");
    }
    harness.press("Escape").await;
    assert!(harness.app.file_ops.rename.is_none());
    harness.press("Shift+F6").await;
    assert_eq!(
        harness.app.file_ops.rename.as_ref().unwrap().selected,
        (0, 12)
    );
}

#[tokio::test]
async fn inline_rename_uses_the_current_draft_and_selects_dotless_names_whole() {
    let root = tree(&[("file.txt", "text")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness.press("ArrowDown").await;
    harness.press("Shift+F6").await;
    harness
        .send(Message::FileOps(FileOpsMsg::RenameInput(
            "\u{e7}al\u{131}\u{15f}ma.\u{f6}zet".into(),
        )))
        .await;
    for expected in [(0, 7), (8, 12), (0, 12)] {
        harness.press("Shift+F6").await;
        let rename = harness.app.file_ops.rename.as_ref().unwrap();
        assert_eq!(rename.selected, expected);
        assert_eq!(rename.text, "\u{e7}al\u{131}\u{15f}ma.\u{f6}zet");
        assert_eq!(rename.original, "file.txt");
    }
    harness
        .send(Message::FileOps(FileOpsMsg::RenameInput("README".into())))
        .await;
    for _ in 0..4 {
        harness.press("Shift+F6").await;
        assert_eq!(
            harness.app.file_ops.rename.as_ref().unwrap().selected,
            (0, 6)
        );
    }
}

#[tokio::test]
async fn dotless_entries_start_with_the_entire_name_selected() {
    let root = tree(&[("README", "text")]);
    let harness = Harness::open(root.path(), root.path()).await;
    let mut rename =
        InlineRename::open(PanelId::Left, &harness.app.pane(PanelId::Left).state, false).unwrap();
    for _ in 0..4 {
        assert_eq!(rename.selected, (0, 6));
        rename.cycle_selection();
    }
}
