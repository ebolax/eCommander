use super::*;
#[tokio::test]
async fn all_consent_is_shared_only_within_one_operation() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let work = scope(async {
        approve(Path::new("/protected/a"), Action::Write, &tx)
            .await
            .unwrap();
        scope(approve(Path::new("/protected/b"), Action::Write, &tx))
            .await
            .unwrap();
    });
    let answer = async {
        let prompt = rx.recv().await.unwrap();
        assert!(prompt.pending());
        prompt.answer(true, true);
    };
    tokio::join!(work, answer);
    assert!(rx.try_recv().is_err());
    let work = scope(approve(Path::new("/protected/c"), Action::Write, &tx));
    let answer = async {
        rx.recv().await.unwrap().answer(false, false);
    };
    let (result, ()) = tokio::join!(work, answer);
    assert!(matches!(result, Err(VfsError::Cancelled { .. })));
}
#[tokio::test]
async fn individual_consent_does_not_cover_the_next_item() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let work = scope(async {
        approve(Path::new("/a"), Action::Delete, &tx).await.unwrap();
        approve(Path::new("/b"), Action::Delete, &tx).await.unwrap();
    });
    let answer = async {
        for _ in 0..2 {
            rx.recv().await.unwrap().answer(true, false);
        }
    };
    tokio::join!(work, answer);
}
#[tokio::test]
async fn prompt_becomes_stale_when_request_is_cancelled() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut future = Box::pin(approve(Path::new("/a"), Action::Write, &tx));
    let prompt = tokio::select! {
        result = &mut future => panic!("answered without approval: {result:?}"),
        prompt = rx.recv() => prompt.unwrap(),
    };
    assert!(prompt.pending());
    // Dropping an owning future closes its answer receiver; no privileged request starts.
    drop(future);
    assert!(!prompt.pending());
}

#[tokio::test]
async fn queue_cancellation_closes_pending_consent() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let result = operation(
        Arc::new(AtomicBool::new(false)),
        approve(Path::new("/protected"), Action::Trash, &tx),
        std::future::ready(()),
    )
    .await;
    assert!(matches!(result, Err(VfsError::Cancelled { .. })));
    assert!(!rx.recv().await.unwrap().pending());
}
