use super::*;
#[tokio::test(start_paused = true)]
async fn ordinary_io_deadline_still_expires() {
    assert_eq!(
        timed(Duration::from_secs(2), std::future::pending::<()>()).await,
        None
    );
}
#[tokio::test(start_paused = true)]
async fn approval_wait_does_not_use_io_deadline() {
    let result = timed(Duration::from_secs(2), async {
        let waiting = Waiting::new();
        sleep(Duration::from_secs(60)).await;
        drop(waiting);
        sleep(Duration::from_secs(1)).await;
        42
    })
    .await;
    assert_eq!(result, Some(42));
}
