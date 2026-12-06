use super::*;
use crate::app::{
    Effect, Message,
    archive_ops::{ArchiveDialog, PackStep},
    harness::{Harness, tree},
};
use rc_engine::{Command, PackFormat};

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
