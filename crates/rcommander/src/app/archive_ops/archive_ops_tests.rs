use rc_engine::{
    BarButton, BarItem, BarPlace, BarSpec, ButtonAction, ButtonBar, Command, CommandKind,
    CommandRef, MaskRequest, PanelId, UserCommandDraft,
};

use super::{ArchiveDialog, ArchiveMsg, PackStep};
use crate::app::{
    Effect, Message,
    button_bar::{BbMsg, MenuMsg},
    harness::{Harness, tree},
    internal_command::InternalCmdMsg,
    palette::{PaletteMsg, menu_bar::MenuBarMsg},
};

#[tokio::test]
async fn pack_and_unpack_use_independent_window_geometry() {
    use crate::app::{dialog_windows::DialogWindow, window_state::Geometry};

    let source = tree(&[("sample.txt", "payload"), ("sample.zip", "archive fixture")]);
    let other = tree(&[]);
    let mut harness = Harness::open(source.path(), other.path()).await;
    harness.app.dialog_windows.own = true;
    let engine = harness.app.engine().clone();
    for (mask, command, expected, absent) in [
        (
            "*.txt",
            Command::ArchivePackHere {},
            DialogWindow::Archive,
            DialogWindow::Extract,
        ),
        (
            "*.zip",
            Command::ArchiveExtractHere {},
            DialogWindow::Extract,
            DialogWindow::Archive,
        ),
    ] {
        engine
            .dispatch(Command::SelectByMask(MaskRequest {
                panel: None,
                mask: Some(mask.into()),
            }))
            .await
            .unwrap();
        engine.dispatch(command).await.unwrap();
        harness.settle().await;
        let wanted = harness.app.wanted_windows();
        assert!(wanted.contains(&expected));
        assert!(!wanted.contains(&absent));
        let geometry = harness
            .app
            .dialog_windows
            .geometry(expected, Geometry::default());
        assert_eq!(geometry.height, expected.default_size().height);
        assert!(expected.modal());
        harness.send(Message::Archive(ArchiveMsg::Close)).await;
    }
    assert_ne!(DialogWindow::Archive.key(), DialogWindow::Extract.key());
    assert_eq!(DialogWindow::Extract.default_size().height, 300.0);
}

#[tokio::test]
async fn pack_here_and_unpack_here_round_trip_in_the_source_folder() {
    let source = tree(&[("sample.txt", "round-trip payload")]);
    let other = tree(&[]);
    let mut harness = Harness::open(source.path(), other.path()).await;
    let engine = harness.app.engine().clone();
    engine
        .dispatch(Command::SelectByMask(MaskRequest {
            panel: None,
            mask: Some("*.txt".into()),
        }))
        .await
        .expect("select file");
    engine
        .dispatch(Command::ArchivePackHere {})
        .await
        .expect("pack dialog");
    harness.settle().await;
    harness.send(Message::Archive(ArchiveMsg::Confirm)).await;
    harness
        .send(Message::Archive(ArchiveMsg::Checked(false)))
        .await;
    let jobs = engine.ops().jobs();
    assert_eq!(jobs.len(), 1);
    engine.ops().wait(jobs[0].id).await.expect("pack finished");
    assert!(source.path().join("sample.zip").is_file());
    assert!(
        std::fs::read_dir(other.path())
            .expect("other folder")
            .next()
            .is_none()
    );

    std::fs::remove_file(source.path().join("sample.txt")).expect("remove original fixture");
    engine
        .dispatch(Command::Refresh { panel: None })
        .await
        .expect("refresh files");
    engine
        .dispatch(Command::SelectByMask(MaskRequest {
            panel: None,
            mask: Some("*.zip".into()),
        }))
        .await
        .expect("select archive");
    engine
        .dispatch(Command::ArchiveExtractHere {})
        .await
        .expect("unpack dialog");
    harness.settle().await;
    harness
        .send(Message::Archive(ArchiveMsg::OwnFolder(false)))
        .await;
    harness.send(Message::Archive(ArchiveMsg::Confirm)).await;
    let jobs = engine.ops().jobs();
    assert_eq!(jobs.len(), 2);
    for job in jobs {
        engine
            .ops()
            .wait(job.id)
            .await
            .expect("archive operation finished");
    }
    assert_eq!(
        std::fs::read_to_string(source.path().join("sample.txt")).expect("extracted file"),
        "round-trip payload"
    );
    assert!(
        std::fs::read_dir(other.path())
            .expect("other folder")
            .next()
            .is_none()
    );
}

#[tokio::test]
async fn here_commands_use_the_active_folder_from_every_internal_command_entry_point() {
    let left = tree(&[("left.txt", "left"), ("left.zip", "not yet extracted")]);
    let right = tree(&[("right.txt", "right"), ("right.zip", "not yet extracted")]);
    for (alias, pack) in [("cm_packfileshere", true), ("cm_unpackfileshere", false)] {
        for panel in [PanelId::Left, PanelId::Right] {
            for route in [
                "selector",
                "toolbar",
                "overflow",
                "user_command",
                "registry",
            ] {
                let mut harness = Harness::open_with_db(left.path(), right.path()).await;
                if panel == PanelId::Right {
                    harness.press("Tab").await;
                }
                let engine = harness.app.engine().clone();
                engine
                    .dispatch(Command::SelectByMask(MaskRequest {
                        panel: Some(panel),
                        mask: Some(if pack { "*.txt" } else { "*.zip" }.into()),
                    }))
                    .await
                    .expect("select source");
                harness.settle().await;
                let action = CommandRef {
                    kind: CommandKind::Internal,
                    command: alias.into(),
                    ..Default::default()
                };
                match route {
                    "selector" => {
                        harness
                            .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
                                "commands.execute_internal".into(),
                            ))))
                            .await;
                        for message in [
                            InternalCmdMsg::Filter(alias.into()),
                            InternalCmdMsg::Choose(0),
                            InternalCmdMsg::Run,
                        ] {
                            harness.send(Message::InternalCommand(message)).await;
                        }
                        assert!(harness.app.internal_command.is_none());
                    }
                    "toolbar" | "overflow" => {
                        harness.app.button_bar.bars = vec![ButtonBar {
                            id: 1,
                            name: "Default".into(),
                            spec: BarSpec {
                                version: rc_engine::button_bars::SPEC_VERSION,
                                items: vec![BarItem::Button(BarButton {
                                    action: ButtonAction::Command(action),
                                    icon: None,
                                    tooltip: String::new(),
                                })],
                            },
                        }];
                        if route == "overflow" {
                            harness
                                .send(Message::ButtonBar(BbMsg::More(BarPlace::Horizontal, 0)))
                                .await;
                            harness
                                .send(Message::ButtonBar(BbMsg::Menu(MenuMsg::Pick(0))))
                                .await;
                        } else {
                            harness
                                .send(Message::ButtonBar(BbMsg::Press(BarPlace::Horizontal, 0)))
                                .await;
                        }
                    }
                    "user_command" => {
                        engine
                            .dispatch(Command::SaveUserCommand {
                                id: None,
                                command: UserCommandDraft {
                                    name: "em_here".into(),
                                    action,
                                    tooltip: String::new(),
                                    icon_path: String::new(),
                                    icon_index: 0,
                                },
                            })
                            .await
                            .expect("save command");
                        engine
                            .dispatch(Command::RunUserCommand {
                                name: "em_here".into(),
                                panel: None,
                                params: None,
                            })
                            .await
                            .expect("run command");
                        harness.settle().await;
                    }
                    "registry" => {
                        let command = if pack {
                            Command::ArchivePackHere {}
                        } else {
                            Command::ArchiveExtractHere {}
                        };
                        engine.dispatch(command).await.expect("request dialog");
                        harness.settle().await;
                    }
                    _ => unreachable!(),
                }
                let folder = if panel == PanelId::Left {
                    left.path()
                } else {
                    right.path()
                };
                let stem = if panel == PanelId::Left {
                    "left"
                } else {
                    "right"
                };
                match harness
                    .app
                    .archive
                    .as_ref()
                    .expect("archive options dialog")
                {
                    ArchiveDialog::Pack(dialog) if pack => {
                        assert_eq!(dialog.panel, panel);
                        assert_eq!(dialog.target_panel, panel);
                        assert_eq!(dialog.sources, [format!("{stem}.txt")]);
                        assert_eq!(
                            dialog.name,
                            folder.join(format!("{stem}.zip")).display().to_string()
                        );
                        assert_eq!(dialog.base.path, folder);
                        assert_eq!(dialog.step, PackStep::Editing);
                        assert!(!dialog.adding);
                    }
                    ArchiveDialog::Extract(dialog) if !pack => {
                        assert_eq!(dialog.panel, panel);
                        assert_eq!(dialog.target_panel, panel);
                        assert_eq!(dialog.archives, [format!("{stem}.zip")]);
                        assert_eq!(dialog.target, folder.display().to_string());
                    }
                    _ => panic!("{alias} from {route} opened the wrong dialog"),
                }
                assert!(engine.ops().jobs().is_empty(), "confirmation required");
                let mut effects = harness.app.apply(Message::Archive(ArchiveMsg::Confirm));
                if pack {
                    assert!(matches!(effects.as_slice(), [Effect::Task(_)]));
                    effects = harness
                        .app
                        .apply(Message::Archive(ArchiveMsg::Checked(false)));
                }
                let [Effect::Ops(submit)] = effects.as_slice() else {
                    panic!("confirmed archive operation");
                };
                match &submit.command {
                    Command::ArchivePack {
                        target_panel,
                        target: Some(target),
                        ..
                    }
                    | Command::ArchiveExtract {
                        target_panel,
                        target: Some(target),
                        ..
                    } => {
                        assert_eq!(*target_panel, Some(panel));
                        let expected = if pack {
                            folder.join(format!("{stem}.zip"))
                        } else {
                            folder.to_owned()
                        };
                        assert_eq!(*target, expected.display().to_string());
                    }
                    _ => panic!("keep the active destination through submission"),
                }
            }
        }
    }
}

#[tokio::test]
#[ignore = "requires an installed RAR executable; set RC_TEST_RAR for a custom path"]
async fn rar_panel_update_adds_with_f5_and_deletes_with_f8() {
    let tool = std::env::var_os("RC_TEST_RAR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "/opt/homebrew/bin/rar".into());
    let source = tree(&[("added.txt", "payload")]);
    let target = tree(&[]);
    let archive = target.path().join("example.rar");
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../rc-vfs/tests/fixtures/archives/stored-rar4.rar"),
        &archive,
    )
    .unwrap();
    let mut h = Harness::open_with_db(source.path(), target.path()).await;
    let engine = h.app.engine().clone();
    engine
        .set_protected_setting(
            rc_engine::settings::RAR_COMMAND_KEY,
            &serde_json::json!(tool),
        )
        .await
        .unwrap();
    for key in [
        "Tab",
        "ArrowDown",
        "Ctrl+PageDown",
        "Tab",
        "ArrowDown",
        "F5",
    ] {
        h.press(key).await;
    }
    let Some(ArchiveDialog::Pack(pack)) = &h.app.archive else {
        panic!("RAR add dialog")
    };
    assert!(pack.adding);
    assert_eq!(pack.settings.format, rc_engine::PackFormat::Rar);
    assert!(pack.settings.level <= 5);
    for adding in [true, false] {
        if !adding {
            h.press("Tab").await;
            engine
                .dispatch(Command::SelectByMask(MaskRequest {
                    panel: Some(PanelId::Right),
                    mask: Some("added.txt".into()),
                }))
                .await
                .unwrap();
            h.settle().await;
            h.press("F8").await;
            assert!(matches!(h.app.archive, Some(ArchiveDialog::Delete(_))));
        }
        h.send(Message::Archive(ArchiveMsg::Confirm)).await;
        let id = engine
            .ops()
            .jobs()
            .iter()
            .map(|job| job.id)
            .max()
            .expect("update");
        let done = tokio::time::timeout(std::time::Duration::from_secs(10), engine.ops().wait(id))
            .await
            .unwrap()
            .unwrap();
        assert!(done.failures.is_empty(), "{:?}", done.failures);
        h.settle().await;
        let pane = h.app.pane(PanelId::Right);
        assert_eq!(pane.entries().iter().any(|e| e.name == "added.txt"), adding);
        assert!(pane.entries().iter().any(|e| e.name == "empty.txt"));
    }
}
