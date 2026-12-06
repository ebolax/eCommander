use rc_engine::{Command, CommandKind, CommandRef, UserCommandDraft};

use crate::app::{
    Message,
    archive_ops::ArchiveDialog,
    harness::{Harness, tree},
    palette::{PaletteMsg, menu_bar::MenuBarMsg},
};

#[tokio::test]
async fn internal_archive_commands_open_file_menu_dialogs_without_submitting_jobs() {
    let root = tree(&[
        ("one.txt", "one"),
        ("two.zip", "not extracted before confirmation"),
    ]);
    let target = tree(&[]);
    for (row, alias) in [
        ("archive.pack", "cm_packfiles"),
        ("archive.extract", "cm_unpackfiles"),
    ] {
        for internal in [
            row.to_owned(),
            alias.to_owned(),
            format!("panel.select_all,{alias}"),
        ] {
            let mut harness = Harness::open_with_db(root.path(), target.path()).await;
            harness.press("Meta+A").await;
            harness
                .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                    row.into(),
                ))))
                .await;
            let menu = harness
                .app
                .archive
                .take()
                .expect("File menu archive dialog");
            let engine = harness.app.engine().clone();
            engine
                .dispatch(Command::SaveUserCommand {
                    id: None,
                    command: UserCommandDraft {
                        name: "em_archive_dialog".into(),
                        action: CommandRef {
                            kind: CommandKind::Internal,
                            command: internal.clone(),
                            ..Default::default()
                        },
                        tooltip: String::new(),
                        icon_path: String::new(),
                        icon_index: 0,
                    },
                })
                .await
                .expect("save internal command");
            engine
                .dispatch(Command::RunUserCommand {
                    name: "em_archive_dialog".into(),
                    panel: None,
                    params: None,
                })
                .await
                .expect("run internal command");
            harness.settle().await;
            let dialog = harness
                .app
                .archive
                .as_ref()
                .expect("internal command archive dialog");
            match (menu, dialog) {
                (ArchiveDialog::Pack(menu), ArchiveDialog::Pack(internal)) => {
                    assert_eq!(internal.panel, menu.panel);
                    assert_eq!(internal.sources, menu.sources);
                    assert_eq!(internal.name, menu.name);
                    assert_eq!(internal.settings, menu.settings);
                    assert_eq!(internal.step, menu.step);
                }
                (ArchiveDialog::Extract(menu), ArchiveDialog::Extract(internal)) => {
                    assert_eq!(internal.panel, menu.panel);
                    assert_eq!(internal.archives, menu.archives);
                    assert_eq!(internal.target, menu.target);
                    assert_eq!(internal.mask, menu.mask);
                    assert_eq!(internal.own_folder, menu.own_folder);
                    assert_eq!(internal.keep_paths, menu.keep_paths);
                    assert_eq!(internal.conflict, menu.conflict);
                }
                _ => panic!("{internal} must open the File menu's archive dialog"),
            }
            assert!(
                engine.ops().jobs().is_empty(),
                "{internal} must wait for confirmation"
            );
        }
    }
}
