use super::*;

#[tokio::test]
async fn cancelling_staged_volume_publication_preserves_the_old_set() {
    let root = tempfile::tempdir().expect("tempdir");
    let target = root.path().join("data.zip");
    let stage = tempfile::tempdir_in(root.path()).expect("stage");
    std::fs::write(stage.path().join("new-1"), vec![7; 32_000]).expect("new part");
    let ready = Ready { stage, count: 1 };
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
