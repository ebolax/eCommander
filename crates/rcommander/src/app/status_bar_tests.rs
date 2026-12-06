use super::INFO_DURATION;
use crate::app::{
    Message,
    harness::{Harness, tree},
};
use std::time::Instant;

#[tokio::test]
async fn status_messages_expire_after_five_seconds_and_preserve_startup_notices() {
    let root = tree(&[]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness.app.notice = Some("Startup problem".into());
    let before = Instant::now();
    harness.app.show_info("Copied".into());
    let deadline = harness.app.info_deadline.unwrap();
    assert!(deadline >= before + INFO_DURATION);
    assert!(deadline <= Instant::now() + INFO_DURATION);
    assert_eq!(INFO_DURATION.as_secs(), 5);
    assert_eq!(harness.app.info.as_deref(), Some("Copied"));
    harness.send(Message::InfoExpired(deadline)).await;
    assert!(harness.app.info.is_none());
    assert!(harness.app.info_deadline.is_none());
    assert_eq!(harness.app.notice.as_deref(), Some("Startup problem"));
}

#[tokio::test]
async fn repeated_status_messages_restart_the_timeout_and_ignore_old_expirations() {
    let root = tree(&[]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness.app.show_info("Copied".into());
    let old_deadline = harness.app.info_deadline.unwrap();
    harness.app.show_info("Copied".into());
    let new_deadline = harness.app.info_deadline.unwrap();
    assert!(new_deadline > old_deadline);
    harness.send(Message::InfoExpired(old_deadline)).await;
    assert_eq!(harness.app.info.as_deref(), Some("Copied"));
    assert_eq!(harness.app.info_deadline, Some(new_deadline));
    harness.send(Message::InfoExpired(new_deadline)).await;
    assert!(harness.app.info.is_none());
}
