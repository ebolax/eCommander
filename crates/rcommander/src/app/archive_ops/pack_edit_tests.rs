use super::*;
use crate::app::{
    Effect, Message,
    archive_ops::{ArchiveDialog, PackStep},
    harness::{Harness, tree},
};
use rc_engine::{Command, PackFormat};

#[tokio::test]
async fn pack_volume_size_validation_format_changes_and_existing_part_confirmation() {
    let source = tree(&[("sample.txt", "payload")]);
    let other = tree(&[]);
    let mut harness = Harness::open(source.path(), other.path()).await;
    let engine = harness.app.engine().clone();
    engine
        .dispatch(Command::SelectByMask(rc_engine::MaskRequest {
            panel: None,
            mask: Some("*.txt".into()),
        }))
        .await
        .expect("selection");
    engine
        .dispatch(Command::ArchivePackHere {})
        .await
        .expect("open");
    harness.settle().await;
    for value in ["0", "-1", "invalid", "18446744073709551615"] {
        harness
            .app
            .apply(Message::Archive(ArchiveMsg::VolumeSize(value.into())));
        assert!(
            harness
                .app
                .apply(Message::Archive(ArchiveMsg::Confirm))
                .is_empty(),
            "invalid size: {value}"
        );
    }
    harness
        .app
        .apply(Message::Archive(ArchiveMsg::VolumeSize("1".into())));
    let Some(ArchiveDialog::Pack(pack)) = harness.app.archive.as_ref() else {
        panic!("pack");
    };
    assert_eq!(pack.settings.volume_size, Some(1 << 20));
    let target = std::path::PathBuf::from(&pack.name);
    assert!(!output_exists(&target, pack.settings).await.expect("absent"));
    let first = target.with_file_name(format!(
        "{}.001",
        target.file_name().expect("name").to_string_lossy()
    ));
    std::fs::write(&first, b"old part").expect("old volume");
    assert!(
        output_exists(&target, pack.settings)
            .await
            .expect("existing")
    );
    harness
        .app
        .apply(Message::Archive(ArchiveMsg::Format(FormatChoice(
            PackFormat::TarGz,
        ))));
    let Some(ArchiveDialog::Pack(pack)) = harness.app.archive.as_ref() else {
        panic!("pack");
    };
    assert!(pack.volume_size_mib.is_empty());
    assert_eq!(pack.settings.volume_size, None);
}

#[tokio::test]
async fn pack_dialog_submits_numbered_output_and_the_chosen_volume_size() {
    let source = tree(&[("sample.txt", "payload")]);
    let other = tree(&[]);
    let mut harness = Harness::open(source.path(), other.path()).await;
    let engine = harness.app.engine().clone();
    engine
        .dispatch(Command::SelectByMask(rc_engine::MaskRequest {
            panel: None,
            mask: Some("*.txt".into()),
        }))
        .await
        .expect("selection");
    engine
        .dispatch(Command::ArchivePackHere {})
        .await
        .expect("open");
    harness.settle().await;
    harness
        .app
        .apply(Message::Archive(ArchiveMsg::VolumeSize("1".into())));
    harness.app.apply(Message::Archive(ArchiveMsg::Confirm));
    let effects = harness
        .app
        .apply(Message::Archive(ArchiveMsg::Checked(false)));
    let [Effect::Ops(submit)] = effects.as_slice() else {
        panic!("submit");
    };
    assert!(
        matches!(&submit.command, Command::ArchivePack { settings, .. } if settings.volume_size == Some(1 << 20))
    );
    engine.dispatch(submit.command.clone()).await.expect("pack");
    for job in engine.ops().jobs() {
        assert!(
            engine
                .ops()
                .wait(job.id)
                .await
                .expect("done")
                .failures
                .is_empty()
        );
    }
    assert!(source.path().join("sample.zip.001").is_file());
    assert!(!source.path().join("sample.zip").exists());
    assert!(!other.path().join("sample.zip.001").exists());
}

#[tokio::test]
async fn gzip_pack_keeps_the_filename_and_routes_to_the_selected_panel() {
    let source = tree(&[("sample.txt", "plain gzip payload")]);
    let other = tree(&[]);
    let mut harness = Harness::open(source.path(), other.path()).await;
    let engine = harness.app.engine().clone();
    engine
        .dispatch(Command::SelectByMask(rc_engine::MaskRequest {
            panel: None,
            mask: Some("*.txt".into()),
        }))
        .await
        .expect("selection");
    engine
        .dispatch(Command::ArchivePackHere {})
        .await
        .expect("open");
    harness.settle().await;
    harness
        .app
        .apply(Message::Archive(ArchiveMsg::Format(FormatChoice(
            PackFormat::Gzip,
        ))));
    let Some(ArchiveDialog::Pack(pack)) = harness.app.archive.as_ref() else {
        panic!("pack");
    };
    assert_eq!(
        std::path::Path::new(&pack.name),
        source.path().join("sample.txt.gz")
    );
    assert!(!supports_password(pack));
    assert!(selection_valid(pack));
    harness.app.apply(Message::Archive(ArchiveMsg::Confirm));
    let effects = harness
        .app
        .apply(Message::Archive(ArchiveMsg::Checked(false)));
    let [Effect::Ops(submit)] = effects.as_slice() else {
        panic!("submit");
    };
    engine.dispatch(submit.command.clone()).await.expect("pack");
    for job in engine.ops().jobs() {
        assert!(
            engine
                .ops()
                .wait(job.id)
                .await
                .expect("done")
                .failures
                .is_empty()
        );
    }
    assert!(source.path().join("sample.txt.gz").is_file());
    assert!(!other.path().join("sample.txt.gz").exists());
    // Direct engine packing without a target uses the opposite panel and the full filename.
    engine
        .dispatch(Command::ArchivePack {
            password: None,
            panel: None,
            target_panel: None,
            sources: vec!["sample.txt".into()],
            target: None,
            settings: rc_engine::PackSettings {
                format: PackFormat::Gzip,
                ..Default::default()
            },
            options: Default::default(),
        })
        .await
        .expect("direct pack");
    for job in engine.ops().jobs() {
        assert!(
            engine
                .ops()
                .wait(job.id)
                .await
                .expect("done")
                .failures
                .is_empty()
        );
    }
    assert!(other.path().join("sample.txt.gz").is_file());
}

#[tokio::test]
async fn gzip_multiple_selection_uses_one_stream_per_file() {
    let source = tree(&[("a.txt", "alpha"), ("b.txt", "beta")]);
    let other = tree(&[]);
    let mut harness = Harness::open(source.path(), other.path()).await;
    let engine = harness.app.engine().clone();
    engine
        .dispatch(Command::SelectByMask(rc_engine::MaskRequest {
            panel: None,
            mask: Some("*.txt".into()),
        }))
        .await
        .expect("selection");
    engine
        .dispatch(Command::ArchivePackHere {})
        .await
        .expect("open");
    harness.settle().await;
    harness
        .app
        .apply(Message::Archive(ArchiveMsg::Format(FormatChoice(
            PackFormat::Gzip,
        ))));
    let Some(ArchiveDialog::Pack(pack)) = harness.app.archive.as_ref() else {
        panic!("pack");
    };
    assert!(pack.settings.each_own_archive);
    assert_eq!(std::path::Path::new(&pack.name), source.path());
    harness.app.apply(Message::Archive(ArchiveMsg::Option(
        PackOption::EachOwn,
        false,
    )));
    let effects = harness.app.apply(Message::Archive(ArchiveMsg::Confirm));
    assert!(
        effects.is_empty(),
        "multiple files cannot share one gzip stream"
    );
    assert!(engine.ops().jobs().is_empty());
}

#[tokio::test]
async fn pack_password_confirmation_and_format_changes_preserve_safe_defaults() {
    let source = tree(&[("sample.txt", "payload")]);
    let other = tree(&[]);
    let mut harness = Harness::open(source.path(), other.path()).await;
    harness
        .app
        .engine()
        .dispatch(Command::SelectByMask(rc_engine::MaskRequest {
            panel: None,
            mask: Some("*.txt".into()),
        }))
        .await
        .expect("select source");
    harness
        .app
        .engine()
        .dispatch(Command::ArchivePackHere {})
        .await
        .expect("open");
    harness.settle().await;
    harness
        .app
        .apply(Message::Archive(ArchiveMsg::PackPassword(Typed::from(
            "canary",
        ))));
    let effects = harness.app.apply(Message::Archive(ArchiveMsg::Confirm));
    assert!(effects.is_empty(), "mismatched passwords do not submit");
    assert!(
        matches!(harness.app.archive, Some(ArchiveDialog::Pack(ref pack)) if pack.step == PackStep::Editing)
    );
    harness
        .app
        .apply(Message::Archive(ArchiveMsg::PackPasswordConfirm(
            Typed::from("canary"),
        )));
    let Some(ArchiveDialog::Pack(pack)) = harness.app.archive.as_ref() else {
        panic!("pack");
    };
    assert!(passwords_match(pack));
    assert!(supports_password(pack));
    assert!(!format!("{pack:?}").contains("canary"));
    harness
        .app
        .apply(Message::Archive(ArchiveMsg::Format(FormatChoice(
            PackFormat::Tar,
        ))));
    let Some(ArchiveDialog::Pack(pack)) = harness.app.archive.as_ref() else {
        panic!("pack");
    };
    assert!(!supports_password(pack));
    assert!(pack.password.expose_secret().is_empty());
    assert!(pack.password_confirm.expose_secret().is_empty());
    harness
        .app
        .apply(Message::Archive(ArchiveMsg::Format(FormatChoice(
            PackFormat::SevenZ,
        ))));
    let Some(ArchiveDialog::Pack(pack)) = harness.app.archive.as_ref() else {
        panic!("pack");
    };
    assert!(supports_password(pack));
    assert!(passwords_match(pack));
}

#[tokio::test]
async fn pack_password_reaches_the_engine_without_being_serialized() {
    use rc_vfs::{ArchiveFs, ArchiveSettings, LocalFs, Vfs};
    use std::{path::Path, sync::Arc};

    for format in [PackFormat::Zip, PackFormat::SevenZ] {
        let source = tree(&[("sample.txt", "private payload")]);
        let other = tree(&[]);
        let mut harness = Harness::open(source.path(), other.path()).await;
        let engine = harness.app.engine().clone();
        engine
            .dispatch(Command::SelectByMask(rc_engine::MaskRequest {
                panel: None,
                mask: Some("*.txt".into()),
            }))
            .await
            .expect("select source");
        engine
            .dispatch(Command::ArchivePackHere {})
            .await
            .expect("open");
        harness.settle().await;
        for message in [
            ArchiveMsg::Format(FormatChoice(format)),
            ArchiveMsg::PackPassword(Typed::from("ui-password-canary")),
            ArchiveMsg::PackPasswordConfirm(Typed::from("ui-password-canary")),
        ] {
            harness.app.apply(Message::Archive(message));
        }
        let effects = harness.app.apply(Message::Archive(ArchiveMsg::Confirm));
        assert!(matches!(effects.as_slice(), [Effect::Task(_)]));
        let effects = harness
            .app
            .apply(Message::Archive(ArchiveMsg::Checked(false)));
        let [Effect::Ops(submit)] = effects.as_slice() else {
            panic!("pack submit");
        };
        let command = submit.command.clone();
        assert!(
            !serde_json::to_string(&command)
                .expect("json")
                .contains("ui-password-canary")
        );
        assert!(!format!("{command:?}").contains("ui-password-canary"));
        engine.dispatch(command).await.expect("pack");
        let job = engine.ops().jobs()[0].id;
        let done = engine.ops().wait(job).await.expect("finished");
        assert!(done.failures.is_empty(), "{:?}", done.failures);
        let archive = source.path().join(format!("sample.{}", format.extension()));
        let fs = ArchiveFs::open(
            Arc::new(LocalFs::new()) as Arc<dyn Vfs>,
            archive,
            ArchiveSettings::default(),
        )
        .await
        .expect("open")
        .expect("archive");
        let result = match fs.list(Path::new("/")).await {
            Err(error) => Err(error),
            Ok(_) => fs.open_read(Path::new("/sample.txt")).await.map(|_| ()),
        };
        assert_eq!(
            result.expect_err("encrypted archive").code(),
            "password_required"
        );
    }
}

#[tokio::test]
async fn rar_format_uses_the_selected_panel_with_passwords_and_volumes() {
    use rc_engine::settings::RAR_COMMAND_KEY;
    use rc_vault::ExposeSecret as _;
    for here in [false, true] {
        let source = tree(&[("sample.txt", "RAR payload")]);
        let other = tree(&[]);
        let mut harness = Harness::open_with_db(source.path(), other.path()).await;
        let engine = harness.app.engine().clone();
        engine
            .dispatch(Command::SelectByMask(rc_engine::MaskRequest {
                panel: None,
                mask: Some("*.txt".into()),
            }))
            .await
            .unwrap();
        harness.settle().await;
        harness.app.run_bound(if here {
            Command::ArchivePackHere {}
        } else {
            Command::ArchivePack {
                password: None,
                panel: None,
                target_panel: None,
                sources: vec![],
                target: None,
                settings: Default::default(),
                options: Default::default(),
            }
        });
        harness.settle().await;
        harness.app.on_archive(ArchiveMsg::PackPassword(Typed::from(
            "old secret".to_owned(),
        )));
        harness
            .app
            .on_archive(ArchiveMsg::PackPasswordConfirm(Typed::from(
                "old secret".to_owned(),
            )));
        harness.app.on_archive(ArchiveMsg::VolumeSize("1".into()));
        harness
            .app
            .on_archive(ArchiveMsg::Format(FormatChoice(PackFormat::Rar)));
        harness.app.on_archive(ArchiveMsg::Level(9));
        let Some(ArchiveDialog::Pack(pack)) = harness.app.archive.as_ref() else {
            panic!("pack")
        };
        assert_eq!(pack.settings.level, 5);
        assert_eq!(pack.password.expose_secret(), "old secret");
        assert_eq!(pack.password_confirm.expose_secret(), "old secret");
        assert_eq!(pack.settings.volume_size, Some(1 << 20));
        assert!(supports_password(pack));
        assert!(selection_valid(pack));
        assert_eq!(
            std::path::Path::new(&pack.name),
            if here { source.path() } else { other.path() }.join("sample.rar")
        );
        harness.app.on_archive(ArchiveMsg::Confirm);
        let effects = harness.app.on_archive(ArchiveMsg::Checked(false));
        let submit = effects
            .into_iter()
            .find_map(|effect| match effect {
                Effect::Ops(submit) => Some(submit),
                _ => None,
            })
            .unwrap();
        let submitted = submit.run(engine.clone()).await;
        assert_eq!(submitted.result.unwrap_err(), "rar_command_missing");
        assert!(engine.ops().jobs().is_empty());
        // The Programs schema row is saved by the existing protected-settings flow and applies
        // without reopening the app. A native RAR round trip is covered in rc-ops.
        engine
            .set_protected_setting(RAR_COMMAND_KEY, &serde_json::json!("/usr/bin/true"))
            .await
            .unwrap();
        let outcome = engine
            .dispatch(Command::ArchivePack {
                password: None,
                panel: None,
                target_panel: Some(if here {
                    rc_engine::PanelId::Left
                } else {
                    rc_engine::PanelId::Right
                }),
                sources: vec!["sample.txt".into()],
                target: None,
                settings: rc_engine::PackSettings {
                    format: PackFormat::Rar,
                    ..Default::default()
                },
                options: rc_engine::JobOptions {
                    on_error: rc_engine::ErrorPolicy::Cancel,
                    ..Default::default()
                },
            })
            .await
            .unwrap();
        let rc_engine::Outcome::Job(job) = outcome else {
            panic!("job")
        };
        let done = engine.ops().wait(job.id).await.unwrap();
        assert_eq!(
            done.failures[0].code, "rar_failed",
            "the configured executable ran and produced no archive"
        );
        assert!(source.path().join("sample.txt").exists());
    }
}
