use super::*;
use crate::app::harness::{Harness, tree};
use rc_engine::settings::{PROPERTIES_AUTO_COUNT_KEY, stored_bool};

fn dialog(harness: &Harness) -> &PropsDialog {
    harness.app.properties.as_ref().expect("open properties")
}

#[tokio::test]
async fn automatic_count_runs_once_for_the_selected_folders() {
    let root = tree(&[("folder/sub/file", "hello"), ("other/", "")]);
    let mut harness = Harness::headless(root.path()).await;
    harness.press("Meta+A").await;
    harness.press("Alt+Enter").await;
    let props = dialog(&harness);
    assert_eq!(props.phase, Phase::Ready);
    let items = &props.report.as_ref().unwrap().items;
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|item| item.usage.is_some()));
    assert!(
        items
            .iter()
            .any(|item| item.usage.as_ref().unwrap().bytes == 5)
    );
}

#[tokio::test]
async fn disabling_auto_count_keeps_manual_count_available() {
    let db = rc_db::Db::open_in_memory().await.unwrap();
    assert!(stored_bool(&db, PROPERTIES_AUTO_COUNT_KEY).await);
    db.set(PROPERTIES_AUTO_COUNT_KEY, &false).await.unwrap();
    let root = tree(&[("folder/file", "hello")]);
    let mut harness = Harness::headless(root.path()).await;
    harness.app.file_ops.manual_properties_count =
        !stored_bool(&db, PROPERTIES_AUTO_COUNT_KEY).await;
    harness.press("Meta+A").await;
    harness.press("Alt+Enter").await;
    assert!(dialog(&harness).can_count_sizes());
    harness.send(Message::Properties(PropsMsg::Count)).await;
    assert!(!dialog(&harness).can_count_sizes());
    assert_eq!(dialog(&harness).phase, Phase::Ready);
}

#[tokio::test]
async fn file_only_report_does_not_start_a_count() {
    let root = tree(&[("file.txt", "hello")]);
    let mut harness = Harness::headless(root.path()).await;
    harness.press("Meta+A").await;
    harness.press("Alt+Enter").await;
    let props = dialog(&harness);
    assert_eq!(props.phase, Phase::Ready);
    assert_eq!(props.report.as_ref().unwrap().items.len(), 1);
    assert!(!props.can_count_sizes());
}

#[tokio::test]
async fn counting_keeps_the_initial_properties_visible_until_closed() {
    let root = tree(&[("folder/file", "hello")]);
    let mut harness = Harness::headless(root.path()).await;
    harness.press("Meta+A").await;
    let app = &mut harness.app;
    let mut effects = app.apply(Message::Key("Alt+Enter".parse().unwrap()));
    let Effect::Properties(job) = effects.pop().expect("initial report") else {
        panic!("expected a properties job");
    };
    let result = job.run(app.engine().clone()).await;
    let pending = app.properties_finished(result);
    assert!(matches!(pending.as_slice(), [Effect::Properties(_)]));
    let props = app.properties.as_ref().unwrap();
    assert_eq!(props.phase, Phase::Counting);
    assert_eq!(props.report.as_ref().unwrap().items[0].entry.name, "folder");
    assert!(props.form.has_dirs);
    assert!(app.on_properties(PropsMsg::Count).is_empty());
    assert!(app.on_properties(PropsMsg::Confirm).is_empty());
    assert!(app.properties.is_some());
    app.on_properties(PropsMsg::Close);
    assert!(app.properties.is_none());
}
