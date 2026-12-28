use super::{INFO_DURATION, next_deadline};
use crate::app::{
    Message,
    harness::{Harness, tree},
};
use std::time::Instant;

#[test]
fn deadlines_stay_distinct_within_one_clock_tick() {
    let now = Instant::now();
    let first = next_deadline(now, None);
    let second = next_deadline(now, Some(first));
    let third = next_deadline(now, Some(second));
    assert_eq!(first, now + INFO_DURATION);
    assert!(first < second && second < third);
    assert_eq!(next_deadline(first, Some(third)), first + INFO_DURATION);
}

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

#[tokio::test]
async fn panel_command_warnings_expire_independently_and_restore_the_counts() {
    use rc_engine::PanelId;

    let root = tree(&[("file.txt", "data")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    let before = Instant::now();
    harness
        .send(Message::Done(PanelId::Left, Err("history_end")))
        .await;
    harness
        .send(Message::Done(PanelId::Right, Err("history_end")))
        .await;
    let left = harness.app.pane(PanelId::Left).error_deadline.unwrap();
    let right = harness.app.pane(PanelId::Right).error_deadline.unwrap();
    assert!(left >= before + INFO_DURATION);
    assert!(left <= Instant::now() + INFO_DURATION);
    assert!(harness.app.pane(PanelId::Left).error.is_some());
    harness
        .send(Message::PanelErrorExpired(PanelId::Left, left))
        .await;
    let pane = harness.app.pane(PanelId::Left);
    assert!(pane.error.is_none());
    assert!(pane.error_deadline.is_none());
    assert_eq!(pane.summary().files, 1);
    assert!(harness.app.pane(PanelId::Right).error.is_some());
    harness
        .send(Message::PanelErrorExpired(PanelId::Right, right))
        .await;
    assert!(harness.app.pane(PanelId::Right).error.is_none());
}

#[tokio::test]
async fn repeating_a_panel_warning_restarts_its_deadline_and_ignores_stale_expiry() {
    use rc_engine::PanelId;

    let root = tree(&[]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness
        .send(Message::Done(PanelId::Left, Err("history_end")))
        .await;
    let old = harness.app.pane(PanelId::Left).error_deadline.unwrap();
    harness
        .send(Message::Done(PanelId::Left, Err("history_end")))
        .await;
    let new = harness.app.pane(PanelId::Left).error_deadline.unwrap();
    assert!(new > old);
    harness
        .send(Message::PanelErrorExpired(PanelId::Left, old))
        .await;
    assert!(harness.app.pane(PanelId::Left).error.is_some());
    assert_eq!(harness.app.pane(PanelId::Left).error_deadline, Some(new));
    harness
        .send(Message::PanelErrorExpired(PanelId::Left, new))
        .await;
    assert!(harness.app.pane(PanelId::Left).error.is_none());
}
