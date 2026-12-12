use super::*;
use crate::app::{
    harness::{Harness, tree},
    queue_window::{MenuMsg, QueueMsg, QueueWindow, menu::MenuAction},
};
use rc_engine::{JobOptions, VfsPath};
use rc_ops::JobSpec;
use std::{num::NonZeroU32, time::Duration};

#[tokio::test]
async fn queue_open_targets_the_clicked_copy_and_reuses_its_progress_window() {
    let left = tree(&[]);
    let right = tree(&[]);
    let mut h = Harness::open(left.path(), right.path()).await;
    let app = &mut h.app;
    app.dialog_windows.own = true;
    app.file_ops.hide_at_once = false;
    let engine = app.engine().clone();
    let queue = engine.ops();
    let mut ids = Vec::new();
    for (name, list) in [
        ("first", rc_ops::AT_ONCE),
        ("second", rc_ops::DEFAULT_LIST),
        ("third", rc_ops::DEFAULT_LIST),
    ] {
        let source = left.path().join(name);
        std::fs::write(&source, vec![5; 65536]).unwrap();
        let job = queue
            .submit_into(
                JobSpec {
                    kind: JobKind::Copy {
                        sources: vec![VfsPath::local(source)],
                        target: VfsPath::local(right.path()),
                    },
                    options: JobOptions {
                        speed_limit_kbps: NonZeroU32::new(1),
                        ..Default::default()
                    },
                },
                None,
                list,
            )
            .unwrap();
        ids.push(job.id);
    }
    let [first, second, third] = ids[..] else {
        unreachable!()
    };
    tokio::time::timeout(Duration::from_secs(5), async {
        while [first, second]
            .iter()
            .any(|&id| queue.job(id).unwrap().state != JobState::Running)
        {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    app.queue_window = Some(QueueWindow::default());
    app.refresh_queue_window();
    // A restored copy has no tracked window yet, whereas F2 already tracks its submission.
    app.file_ops.jobs.adopt(
        queue.job(second).unwrap(),
        app.active,
        FollowUp::Transfer { deselect: true },
        false,
    );
    app.on_queue(QueueMsg::Open(third));
    assert!(app.file_ops.jobs.foreground().is_none());
    app.on_queue(QueueMsg::Open(first));
    assert!(app.file_ops.jobs.progress_job(first).is_some());
    app.queue_key(&"Meta+a".parse().unwrap());
    assert_eq!(app.queue_window.as_ref().unwrap().chosen().len(), 3);
    app.queue_window.as_mut().unwrap().selected = Some(first);
    app.on_queue(QueueMsg::RowMenu(second));
    let menu = app.queue_window.as_ref().unwrap().menu.as_ref().unwrap();
    assert_eq!(menu.items[0].action, MenuAction::Open(second));
    app.on_queue(QueueMsg::Menu(MenuMsg::Pick(0)));
    assert_eq!(
        app.file_ops.jobs.progress_job(second).unwrap().speed_draft,
        "1"
    );
    assert!(app.queue_window.as_ref().unwrap().menu.is_none());
    app.on_queue(QueueMsg::Open(second));
    assert_eq!(app.file_ops.jobs.foreground_jobs().count(), 2);
    assert_eq!(queue.jobs().len(), 3);
    app.on_file_ops(FileOpsMsg::Background(second));
    app.on_queue(QueueMsg::RowMenu(second));
    queue.cancel(third).unwrap();
    queue.cancel(second).unwrap();
    queue.wait(second).await.unwrap();
    app.on_queue(QueueMsg::Menu(MenuMsg::Pick(0)));
    assert!(app.file_ops.jobs.progress_job(second).is_none());
    queue.cancel(first).unwrap();
    queue.wait(first).await.unwrap();
    queue.wait(third).await.unwrap();
}
