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

async fn wait_for_feed(engine: &rc_engine::Engine, panel: PanelId) -> rc_engine::PanelState {
    let mut events = engine.subscribe();
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let shown = engine.panel(panel);
            assert!(shown.is_feed(), "refresh left the search results");
            if !shown.flat.as_ref().unwrap().loading {
                return shown;
            }
            events.recv().await.unwrap();
        }
    })
    .await
    .expect("feed finished loading")
}

#[tokio::test]
async fn copying_from_a_feed_keeps_the_results_cursor_and_other_selections() {
    use crate::app::{Job, Message, run_job};
    use rc_engine::{CursorTarget, VfsPath};
    for panel in PanelId::BOTH {
        let source = tree(&[
            ("sub/a.txt", "a"),
            ("sub/b.txt", "b"),
            ("other.txt", "other"),
        ]);
        let target = tree(&[]);
        let mut h = if panel == PanelId::Left {
            Harness::open(source.path(), target.path()).await
        } else {
            Harness::open(target.path(), source.path()).await
        };
        let engine = h.app.engine().clone();
        let paths = vec!["sub/a.txt".to_owned(), "sub/b.txt".to_owned()];
        let groups = if panel == PanelId::Left {
            vec![]
        } else {
            vec![1, 1]
        };
        engine
            .dispatch(Command::FeedPaths {
                panel: Some(panel),
                root: None,
                paths: paths.clone(),
                groups,
            })
            .await
            .unwrap();
        let original = wait_for_feed(&engine, panel).await;
        engine
            .dispatch(Command::SetCursor {
                panel: Some(panel),
                target: CursorTarget::Name(paths[1].clone()),
            })
            .await
            .unwrap();
        engine
            .dispatch(Command::ToggleSelection {
                panel: Some(panel),
                names: paths.clone(),
            })
            .await
            .unwrap();
        let job = engine
            .ops()
            .submit(JobSpec {
                kind: JobKind::Copy {
                    sources: vec![VfsPath::local(source.path().join(&paths[1]))],
                    target: VfsPath::local(target.path()),
                },
                options: JobOptions::default(),
            })
            .unwrap();
        let snapshot = engine.ops().wait(job.id).await.unwrap();
        assert_eq!(snapshot.state, JobState::Completed);
        let done = h
            .app
            .file_ops
            .jobs
            .adopt(snapshot, panel, FollowUp::Transfer { deselect: true }, true)
            .unwrap();
        let effects = h.app.job_finished(done, false);
        let [Effect::Dispatch(_, commands)] = effects.as_slice() else {
            panic!("expected follow-up")
        };
        let result = run_job(
            &engine,
            Job {
                panel,
                commands: commands.clone(),
            },
        )
        .await;
        assert!(matches!(result, Message::Done(_, Ok(()))), "{result:?}");
        let shown = wait_for_feed(&engine, panel).await;
        assert_eq!(
            shown.flat.as_ref().unwrap().source,
            original.flat.unwrap().source
        );
        assert!(
            shown
                .entries
                .iter()
                .map(|entry| &entry.name)
                .eq(original.entries.iter().map(|entry| &entry.name))
        );
        assert_eq!(shown.cursor_entry().unwrap().name, paths[1]);
        assert_eq!(shown.selection, ["sub/a.txt"]);
        assert!(engine.panel(panel.other()).index_of("b.txt").is_some());
        assert_eq!(std::fs::read(target.path().join("b.txt")).unwrap(), b"b");
    }
}

#[tokio::test]
async fn automatic_and_manual_refresh_prune_missing_hits_without_leaving_the_feed() {
    use crate::app::{Job, Message, run_job};
    let root = tree(&[("a.txt", "a"), ("b.txt", "b"), ("unrelated", "")]);
    let h = Harness::headless(root.path()).await;
    let engine = h.app.engine();
    let panel = PanelId::Left;
    let paths = vec!["a.txt".to_owned(), "b.txt".to_owned()];
    engine
        .dispatch(Command::FeedPaths {
            panel: Some(panel),
            root: None,
            paths: paths.clone(),
            groups: vec![],
        })
        .await
        .unwrap();
    wait_for_feed(engine, panel).await;
    engine
        .dispatch(Command::ToggleSelection {
            panel: Some(panel),
            names: paths,
        })
        .await
        .unwrap();
    std::fs::remove_file(root.path().join("a.txt")).unwrap();
    let commands = follow_commands(panel, &FollowUp::Delete, true);
    assert!(matches!(
        run_job(engine, Job { panel, commands }).await,
        Message::Done(_, Ok(()))
    ));
    let shown = wait_for_feed(engine, panel).await;
    assert_eq!(shown.entries.len(), 1);
    assert_eq!(shown.selection, ["b.txt"]);
    assert_eq!(shown.cursor_entry().unwrap().name, "b.txt");
    std::fs::remove_file(root.path().join("b.txt")).unwrap();
    let commands = vec![Command::Refresh { panel: None }];
    assert!(matches!(
        run_job(engine, Job { panel, commands }).await,
        Message::Done(_, Ok(()))
    ));
    let shown = wait_for_feed(engine, panel).await;
    assert!(shown.entries.is_empty());
    assert!(shown.selection.is_empty());
}
