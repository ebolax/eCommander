use super::*;
use crate::app::harness::{Harness, tree};
use rc_engine::{DeleteMode, JobOptions};
use rc_ops::JobSpec;

#[tokio::test]
async fn deletion_refreshes_only_related_panels() {
    for scenario in ["unrelated", "same", "descendant", "navigated"] {
        let root = tree(&[
            ("source/file", "data"),
            ("source/sub/kept", "nested"),
            ("other/kept", "kept"),
        ]);
        let source = root.path().join("source");
        let other = match scenario {
            "same" | "navigated" => source.clone(),
            "descendant" => source.join("sub"),
            _ => root.path().join("other"),
        };
        let mut harness = Harness::open(&source, &other).await;
        let job = harness
            .app
            .engine
            .ops()
            .submit(JobSpec {
                kind: JobKind::Delete {
                    sources: vec![rc_engine::VfsPath::local(source.join("file"))],
                    mode: DeleteMode::Permanent,
                },
                options: JobOptions::default(),
            })
            .unwrap();
        let snapshot = harness.app.engine.ops().wait(job.id).await.unwrap();
        if scenario == "navigated" {
            harness
                .app
                .engine
                .dispatch(Command::Navigate {
                    panel: Some(PanelId::Left),
                    path: root.path().join("other").to_string_lossy().into_owned(),
                })
                .await
                .unwrap();
        }
        let related = scenario != "unrelated";
        let done = harness
            .app
            .file_ops
            .jobs
            .adopt(snapshot, PanelId::Left, FollowUp::Delete, true)
            .unwrap();
        let effects = harness.app.job_finished(done, false);
        let [Effect::Dispatch(_, commands)] = effects.as_slice() else {
            panic!("expected refresh commands")
        };
        assert_eq!(commands.len(), if related { 2 } else { 1 });
        assert!(matches!(
            commands[0],
            Command::Refresh {
                panel: Some(PanelId::Left)
            }
        ));
        if related {
            assert!(matches!(
                commands[1],
                Command::Refresh {
                    panel: Some(PanelId::Right)
                }
            ));
        }
    }
}

#[tokio::test]
async fn copying_refreshes_the_destination_and_still_deselects_the_sources() {
    for in_place in [false, true] {
        let root = tree(&[("source/file", "data"), ("other/kept", "kept")]);
        let source = root.path().join("source");
        let other = root.path().join("other");
        let mut harness = Harness::open(&source, &other).await;
        harness
            .app
            .engine
            .dispatch(Command::ToggleSelection {
                panel: Some(PanelId::Left),
                names: vec!["file".into()],
            })
            .await
            .unwrap();
        let kind = if in_place {
            JobKind::CopyAs {
                source: rc_engine::VfsPath::local(source.join("file")),
                target: rc_engine::VfsPath::local(source.join("copied")),
            }
        } else {
            JobKind::Copy {
                sources: vec![rc_engine::VfsPath::local(source.join("file"))],
                target: rc_engine::VfsPath::local(&other),
            }
        };
        let job = harness
            .app
            .engine
            .ops()
            .submit(JobSpec {
                kind,
                options: JobOptions::default(),
            })
            .unwrap();
        let snapshot = harness.app.engine.ops().wait(job.id).await.unwrap();
        assert_eq!(snapshot.state, JobState::Completed);
        let done = harness
            .app
            .file_ops
            .jobs
            .adopt(
                snapshot,
                PanelId::Left,
                FollowUp::Transfer { deselect: true },
                true,
            )
            .unwrap();
        let effects = harness.app.job_finished(done, false);
        let [Effect::Dispatch(_, commands)] = effects.as_slice() else {
            panic!("expected followup commands")
        };
        assert_eq!(commands.len(), 2);
        assert!(
            matches!(&commands[0], Command::ToggleSelection { names, .. } if names == &["file"])
        );
        let expected = if in_place {
            PanelId::Left
        } else {
            PanelId::Right
        };
        assert!(
            matches!(&commands[1], Command::Refresh { panel: Some(panel) } if *panel == expected)
        );
        assert!(source.join("file").exists());
        assert!(
            if in_place {
                source.join("copied")
            } else {
                other.join("file")
            }
            .exists()
        );
    }
}
