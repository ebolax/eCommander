use super::*;

#[tokio::test]
async fn cancelling_staged_volume_publication_preserves_the_old_set() {
    let root = tempfile::tempdir().expect("tempdir");
    let target = root.path().join("data.zip");
    let stage = tempfile::tempdir_in(root.path()).expect("stage");
    std::fs::write(stage.path().join("new-1"), vec![7; 32_000]).expect("new part");
    let ready = Ready {
        stage,
        count: 1,
        naming: Naming::Numbered,
    };
    let first = part_path(&target, 1);
    let second = part_path(&target, 2);
    std::fs::write(&first, b"old first").expect("first");
    std::fs::write(&second, b"old second").expect("second");
    let control = Control::default();
    control.pause();
    let worker = control.clone();
    let output = target.clone();
    let task = tokio::spawn(async move { place(ready, &output, true, &worker).await });
    tokio::task::yield_now().await;
    control.cancel();
    assert!(task.await.expect("join").is_err());
    assert_eq!(std::fs::read(&first).expect("first retained"), b"old first");
    assert_eq!(
        std::fs::read(&second).expect("second retained"),
        b"old second"
    );
    assert_eq!(
        std::fs::read_dir(root.path()).expect("root").count(),
        2,
        "staging cleaned"
    );
}

#[test]
fn rar_volume_matching_handles_padding_case_and_unrelated_unicode_names() {
    let base = Path::new("/tmp/data.rar");
    for name in ["data.part1.rar", "data.part01.rar", "DATA.PART002.RAR"] {
        assert!(is_part(&Path::new("/tmp").join(name), base, false));
    }
    for name in [
        "data.rar",
        "data.part0.rar",
        "data.partx.rar",
        "other.part1.rar",
        "\u{1f600}.rar",
        "data\u{1f600}.part1.rar",
    ] {
        assert!(!is_part(&Path::new("/tmp").join(name), base, false));
    }
}

#[tokio::test]
async fn rar_publication_failure_rolls_back_the_old_single_file_and_volume_set() {
    for naming in [Naming::RarSingle, Naming::RarParts { width: 2 }] {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().join("data.rar");
        let old_part = root.path().join("data.part01.rar");
        std::fs::write(&base, b"old single").unwrap();
        std::fs::write(&old_part, b"old volume").unwrap();
        let stage = tempfile::tempdir_in(root.path()).unwrap();
        // The second staged file is absent: fail after the first file was installed.
        std::fs::write(stage.path().join("new-1"), b"new").unwrap();
        let ready = Ready {
            stage,
            count: 2,
            naming,
        };
        assert!(
            place(ready, &base, true, &Control::default())
                .await
                .is_err()
        );
        assert_eq!(std::fs::read(&base).unwrap(), b"old single");
        assert_eq!(std::fs::read(&old_part).unwrap(), b"old volume");
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 2);
    }
}

#[tokio::test]
async fn rollback_keeps_replaced_or_edited_volumes() {
    let root = tempfile::tempdir().unwrap();
    let part = root.path().join("data.zip.001");
    std::fs::write(&part, b"new").unwrap();
    let stamp = LocalFs.local_stamp(&part).await.unwrap();
    std::fs::write(&part, b"edited").unwrap();
    assert!(remove_installed(&part, stamp).await.is_err());
    assert_eq!(std::fs::read(&part).unwrap(), b"edited");
    let stamp = LocalFs.local_stamp(&part).await.unwrap();
    std::fs::rename(&part, root.path().join("elsewhere")).unwrap();
    std::fs::write(&part, b"rival!").unwrap();
    assert!(remove_installed(&part, stamp).await.is_err());
    assert_eq!(std::fs::read(&part).unwrap(), b"rival!");
}

#[tokio::test]
async fn numbered_failure_restores_all_old_parts_after_first_install() {
    let root = tempfile::tempdir().unwrap();
    let base = root.path().join("data.zip");
    let first = part_path(&base, 1);
    let second = part_path(&base, 2);
    std::fs::write(&first, b"first").unwrap();
    std::fs::write(&second, b"second").unwrap();
    let stage = tempfile::tempdir_in(root.path()).unwrap();
    std::fs::write(stage.path().join("new-1"), b"new").unwrap();
    let ready = Ready {
        stage,
        count: 2,
        naming: Naming::Numbered,
    };
    assert!(
        place(ready, &base, true, &Control::default())
            .await
            .is_err()
    );
    assert_eq!(std::fs::read(&first).unwrap(), b"first");
    assert_eq!(std::fs::read(&second).unwrap(), b"second");
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 2);
}
