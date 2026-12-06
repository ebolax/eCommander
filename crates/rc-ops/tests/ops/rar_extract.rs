//! RAR uses the same queue, password questions and destination guards as other archives.

use std::{
    fs,
    sync::{Arc, Mutex},
};

use rc_ops::{ExtractSettings, JobChange, JobState, Question};
use rc_vfs::ArchivePassword;
use secrecy::SecretString;

use super::extract::{codes, extract, fixture};
use crate::support::Harness;

#[tokio::test]
async fn rar_extract_uses_own_folders_paths_and_masks() {
    let root = tempfile::tempdir().expect("tempdir");
    let harness = Harness::start();
    harness.local();
    for (name, content) in [
        ("stored-rar4.rar", b"hello rar4\n"),
        ("solid-rar5.rar", b"hello rar5\n"),
    ] {
        let done = harness
            .run(extract(
                &[fixture(name)],
                root.path(),
                ExtractSettings {
                    own_folder: true,
                    mask: "hello.txt".into(),
                    ..ExtractSettings::default()
                },
            ))
            .await;
        assert_eq!(done.state, JobState::Completed, "{:?}", done.failures);
        assert!(done.failures.is_empty(), "{:?}", done.failures);
        let folder = name.strip_suffix(".rar").expect("extension");
        assert_eq!(
            fs::read(root.path().join(folder).join("docs/hello.txt")).expect("extracted"),
            content
        );
        assert!(!root.path().join(folder).join("first.bin").exists());
    }
}

#[tokio::test]
async fn rar_extract_refuses_traversal_and_links() {
    let root = tempfile::tempdir().expect("tempdir");
    let harness = Harness::start();
    harness.local();
    let target = root.path().join("out");
    let done = harness
        .run(extract(
            &[fixture("unsafe-rar4.rar")],
            &target,
            ExtractSettings::default(),
        ))
        .await;
    assert_eq!(done.state, JobState::Completed);
    assert_eq!(codes(&done), ["unsafe_entry", "unsafe_entry"]);
    assert!(!root.path().join("escape.txt").exists());
    assert_eq!(fs::read_dir(&target).expect("output").count(), 0);
    let done = harness
        .run(extract(
            &[fixture("solid-rar5.rar")],
            &target,
            ExtractSettings::default(),
        ))
        .await;
    assert_eq!(done.state, JobState::Completed, "{:?}", done.failures);
    assert_eq!(codes(&done), ["link_not_extracted"]);
    assert!(!target.join("link.txt").exists());
    assert_eq!(
        fs::read(target.join("second.bin")).expect("second"),
        "second pattern\n".repeat(65536).as_bytes()
    );
}

#[tokio::test]
async fn rar_extract_asks_again_for_wrong_content_and_header_passwords() {
    for name in ["encrypted-rar5.rar", "encrypted-header-rar5.rar"] {
        let root = tempfile::tempdir().expect("tempdir");
        let harness = Harness::start();
        harness.local();
        let questions = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&questions);
        harness.on_event(move |queue, event| {
            if let JobChange::Question {
                question: Question::Password { wrong, .. },
            } = &event.change
            {
                seen.lock().expect("seen").push(*wrong);
                let typed = if *wrong {
                    "test-password"
                } else {
                    "incorrect-rar-password-canary"
                };
                queue
                    .answer_password(
                        event.job,
                        Some(ArchivePassword::new(SecretString::from(typed))),
                    )
                    .expect("answer");
            }
        });
        let done = harness
            .run(extract(
                &[fixture(name)],
                root.path(),
                ExtractSettings::default(),
            ))
            .await;
        assert_eq!(
            done.state,
            JobState::Completed,
            "{name}: {:?}",
            done.failures
        );
        assert!(done.failures.is_empty(), "{name}: {:?}", done.failures);
        assert_eq!(*questions.lock().expect("questions"), [false, true]);
        assert_eq!(
            fs::read(root.path().join("docs/hello.txt")).expect("extracted"),
            b"hello rar5\n"
        );
        let shown = format!("{done:?}{:?}", harness.events());
        assert!(!shown.contains("incorrect-rar-password-canary"));
        assert!(!shown.contains("test-password"));
    }
}
