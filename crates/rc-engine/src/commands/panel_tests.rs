use crate::{Command, Engine, PanelId, test_support::tree};
use rc_vfs::VfsPath;

#[tokio::test]
async fn up_leaves_search_and_duplicate_results_at_their_root_before_going_to_parent() {
    let root = tree(&[("search/sub/hit.js", "hit"), ("search/other.txt", "other")]);
    let search = root.path().join("search");
    for panel in [PanelId::Left, PanelId::Right] {
        for groups in [Vec::new(), vec![1]] {
            let engine = Engine::open(VfsPath::local(&search), VfsPath::local(&search))
                .await
                .unwrap();
            engine
                .dispatch(Command::FeedPaths {
                    panel: Some(panel),
                    root: None,
                    paths: vec!["sub/hit.js".into()],
                    groups,
                })
                .await
                .unwrap();
            assert!(engine.panel(panel).flat.is_some());
            engine
                .dispatch(Command::Navigate {
                    panel: Some(panel),
                    path: "..".into(),
                })
                .await
                .unwrap();
            let shown = engine.panel(panel);
            assert!(shown.flat.is_none());
            assert_eq!(shown.path, VfsPath::local(&search));
            assert!(shown.entries.iter().any(|entry| entry.name == "sub"));
            assert!(shown.entries.iter().any(|entry| entry.name == "other.txt"));
            assert_eq!(engine.panel(panel.other()).path, VfsPath::local(&search));
            engine
                .dispatch(Command::Navigate {
                    panel: Some(panel),
                    path: "..".into(),
                })
                .await
                .unwrap();
            assert_eq!(engine.panel(panel).path, VfsPath::local(root.path()));
        }
    }
}

#[tokio::test]
async fn explicit_navigation_and_branch_view_up_keep_their_destinations() {
    let root = tree(&[("search/sub/hit.js", "hit")]);
    let search = root.path().join("search");
    let engine = Engine::open(VfsPath::local(&search), VfsPath::local(&search))
        .await
        .unwrap();
    engine
        .dispatch(Command::FeedPaths {
            panel: None,
            root: None,
            paths: vec!["sub/hit.js".into()],
            groups: Vec::new(),
        })
        .await
        .unwrap();
    engine
        .dispatch(Command::Navigate {
            panel: None,
            path: "sub".into(),
        })
        .await
        .unwrap();
    assert_eq!(
        engine.panel(PanelId::Left).path,
        VfsPath::local(search.join("sub"))
    );
    engine
        .dispatch(Command::Navigate {
            panel: None,
            path: search.display().to_string(),
        })
        .await
        .unwrap();
    engine
        .dispatch(Command::BranchView {
            panel: None,
            selection: false,
            show: Some(true),
        })
        .await
        .unwrap();
    engine
        .dispatch(Command::Navigate {
            panel: None,
            path: "..".into(),
        })
        .await
        .unwrap();
    assert_eq!(
        engine.panel(PanelId::Left).path,
        VfsPath::local(root.path())
    );
}
