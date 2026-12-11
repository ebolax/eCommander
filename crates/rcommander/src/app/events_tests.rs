use super::*;
use crate::app::{
    Message,
    harness::{Harness, tree},
};

#[tokio::test]
async fn administrator_lifecycle_reports_failure_success_and_cancellation_as_transient_status() {
    let root = tree(&[]);
    let mut harness = Harness::headless(root.path()).await;
    for (event, expected) in [
        (
            EngineEvent::RunAsAdminPending,
            "Administrator authorization requested.",
        ),
        (
            EngineEvent::RunAsAdminFinished { code: 42 },
            "Command with root privileges failed (error 42).",
        ),
        (
            EngineEvent::RunAsAdminFinished { code: 0 },
            "Command completed successfully with root privileges.",
        ),
        (
            EngineEvent::RunAsAdminCancelled,
            "Administrator authorization was cancelled; nothing was started.",
        ),
    ] {
        harness.send(Message::Engine(event)).await;
        assert_eq!(harness.app.info.as_deref(), Some(expected));
        assert!(harness.app.info_deadline.is_some());
    }
}
