use super::{SearchDialog, SearchMsg};
use crate::app::{
    Effect, Message,
    harness::{Harness, tree},
    internal_command::{InternalCmdMsg, InternalCommandDialog},
};
use rc_engine::{Command, EngineEvent, Keymap, Overrides, PanelId, SearchHit, VfsPath};

fn open(harness: &mut Harness, panel: PanelId, found: bool) {
    let state = &harness.app.pane(panel).state;
    let mut dialog = SearchDialog::new(panel, state.path.path.display().to_string(), true);
    if found {
        let entry = state
            .entries
            .iter()
            .find(|entry| entry.name == "hit.txt")
            .unwrap()
            .clone();
        dialog.results.push(SearchHit {
            path: VfsPath::local(state.path.path.join(&entry.name)),
            entry,
        });
    }
    harness.app.search = Some(dialog);
}

#[tokio::test]
async fn cmd_enter_goes_to_the_current_hit_even_with_a_focused_field() {
    let root = tree(&[("hit.txt", "data"), ("next.txt", "more")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    let panel = PanelId::Left;
    let cmd_enter = "Meta+Enter".parse::<rc_engine::Chord>().unwrap();
    open(&mut harness, panel, false);
    assert!(
        harness
            .app
            .apply(Message::Key(cmd_enter.clone()))
            .is_empty()
    );
    assert!(harness.app.search.as_ref().unwrap().open);

    for captured in [false, true] {
        open(&mut harness, panel, true);
        let app = &mut harness.app;
        let state = &app.pane(panel).state;
        let entry = state
            .entries
            .iter()
            .find(|e| e.name == "next.txt")
            .unwrap()
            .clone();
        let path = VfsPath::local(state.path.path.join(&entry.name));
        app.search
            .as_mut()
            .unwrap()
            .results
            .push(SearchHit { path, entry });
        app.apply(Message::Key("ArrowDown".parse().unwrap()));
        let effects = app.apply(if captured {
            Message::KeyCaptured(cmd_enter.clone())
        } else {
            Message::Key(cmd_enter.clone())
        });
        assert!(!app.search.as_ref().unwrap().open);
        assert!(
            matches!(effects.as_slice(), [Effect::Dispatch(target, commands)]
            if *target == panel && matches!(commands.last(), Some(Command::SetCursor {
                target: rc_engine::CursorTarget::Name(name), ..
            }) if name == "next.txt"))
        );
    }
}

fn fed(effects: &[Effect], panel: PanelId) -> Vec<String> {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::Dispatch(target, commands) if *target == panel => {
                commands.iter().find_map(|command| match command {
                    Command::FeedPaths {
                        panel: Some(target),
                        paths,
                        ..
                    } if *target == panel => Some(paths.clone()),
                    _ => None,
                })
            }
            _ => None,
        })
        .expect("feeds the search's source panel")
}

#[tokio::test]
async fn feed_to_list_shortcut_matches_button_and_internal_entry_points() {
    let root = tree(&[("hit.txt", "data")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    let mut map = Keymap::standard();
    map.assign("Meta+Shift+F12".parse().unwrap(), "files.feed_to_list")
        .unwrap();
    let (map, stale) =
        Keymap::with_overrides(&Overrides::parse(&map.overrides().to_string()).unwrap());
    assert!(stale.is_empty());
    harness.app.keymap = map;
    for panel in [PanelId::Left, PanelId::Right] {
        let mut expected = None;
        for source in ["button", "key", "captured", "bound", "window", "selector"] {
            open(&mut harness, panel, true);
            let effects = match source {
                "button" => harness.app.on_search(SearchMsg::Feed),
                "key" => harness
                    .app
                    .apply(Message::Key("Meta+Shift+F12".parse().unwrap())),
                "captured" => harness
                    .app
                    .apply(Message::KeyCaptured("Meta+Shift+F12".parse().unwrap())),
                "bound" => harness.app.run_bound(Command::FeedSearchResults {}),
                "window" => harness.app.apply(Message::Engine(EngineEvent::WindowRow {
                    name: "files.feed_to_list".into(),
                })),
                _ => {
                    harness.app.internal_command = Some(InternalCommandDialog::new());
                    harness
                        .app
                        .on_internal_command(InternalCmdMsg::Filter("cm_feedtolist".into()));
                    harness.app.on_internal_command(InternalCmdMsg::Choose(0));
                    harness.app.on_internal_command(InternalCmdMsg::Run)
                }
            };
            let paths = fed(&effects, panel);
            assert_eq!(
                paths,
                vec![root.path().join("hit.txt").display().to_string()]
            );
            assert_eq!(expected.get_or_insert(paths.clone()), &paths, "{source}");
            assert!(!harness.app.search.as_ref().unwrap().open, "{source}");
        }
    }
}

#[tokio::test]
async fn feed_to_list_is_inert_without_open_results_and_preserves_captured_text() {
    let root = tree(&[("hit.txt", "data")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    assert!(
        harness
            .app
            .run_bound(Command::FeedSearchResults {})
            .is_empty()
    );
    open(&mut harness, PanelId::Left, false);
    harness
        .app
        .keymap
        .assign("F12".parse().unwrap(), "files.feed_to_list")
        .unwrap();
    assert!(
        harness
            .app
            .apply(Message::Key("F12".parse().unwrap()))
            .is_empty()
    );
    assert!(harness.app.search.as_ref().unwrap().open);
    open(&mut harness, PanelId::Left, true);
    harness
        .app
        .keymap
        .assign("Alt+f".parse().unwrap(), "files.feed_to_list")
        .unwrap();
    assert!(
        harness
            .app
            .apply(Message::KeyCaptured("Alt+f".parse().unwrap()))
            .is_empty()
    );
    assert!(harness.app.search.as_ref().unwrap().open);
    // Unassigned keys must not transfer results.
    assert!(
        harness
            .app
            .apply(Message::Key("Meta+Shift+F11".parse().unwrap()))
            .is_empty()
    );
    assert!(harness.app.search.as_ref().unwrap().open);
    harness.app.on_search(SearchMsg::Close);
    assert!(
        harness
            .app
            .run_bound(Command::FeedSearchResults {})
            .is_empty()
    );
    assert!(
        harness
            .app
            .apply(Message::Key("F12".parse().unwrap()))
            .is_empty()
    );
}

#[tokio::test]
async fn captured_cmd_f_feeds_once_and_reopening_preserves_the_search_mask() {
    let root = tree(&[("hit.txt", "data")]);
    let mut harness = Harness::open(root.path(), root.path()).await;
    harness
        .app
        .keymap
        .assign("Meta+f".parse().unwrap(), "files.feed_to_list")
        .unwrap();
    open(&mut harness, PanelId::Left, true);
    harness.app.search.as_mut().unwrap().form.name = "*.js".into();
    let effects = harness
        .app
        .apply(Message::KeyCaptured("Meta+f".parse().unwrap()));
    assert_eq!(fed(&effects, PanelId::Left).len(), 1);
    assert!(
        harness
            .app
            .apply(Message::KeyCaptured("Meta+f".parse().unwrap()))
            .is_empty()
    );
    harness.app.apply(Message::Engine(EngineEvent::FindFiles {
        panel: PanelId::Left,
    }));
    let dialog = harness.app.search.as_ref().unwrap();
    assert!(dialog.open);
    assert_eq!(dialog.form.name, "*.js");
}

#[tokio::test]
async fn backspace_leaves_fed_results_in_the_search_folder_then_goes_up_normally() {
    let root = tree(&[("search/sub/hit.js", "data"), ("search/other.txt", "other")]);
    let search = root.path().join("search");
    let mut harness = Harness::open(&search, root.path()).await;
    harness
        .app
        .engine()
        .dispatch(Command::FeedPaths {
            panel: Some(PanelId::Left),
            root: None,
            paths: vec!["sub/hit.js".into()],
            groups: Vec::new(),
        })
        .await
        .unwrap();
    harness.settle().await;
    assert!(harness.app.pane(PanelId::Left).state.flat.is_some());
    harness.press("Backspace").await;
    let shown = &harness.app.pane(PanelId::Left).state;
    assert!(shown.flat.is_none());
    assert_eq!(shown.path, VfsPath::local(&search));
    assert!(shown.entries.iter().any(|entry| entry.name == "other.txt"));
    harness.press("Backspace").await;
    assert_eq!(
        harness.app.pane(PanelId::Left).state.path,
        VfsPath::local(root.path())
    );
}

async fn json_hits(harness: &Harness) -> Vec<String> {
    let dialog = harness.app.search.as_ref().unwrap();
    let mut query = dialog.form.query().unwrap();
    query.name = "*.json".to_owned();
    let mut search = dialog
        .scope()
        .start(harness.app.engine(), &query)
        .await
        .unwrap();
    let mut hits = Vec::new();
    while let Some(event) = search.next().await {
        match event {
            rc_engine::SearchEvent::Hit(hit) => hits.push(hit.entry.name),
            rc_engine::SearchEvent::Finished { cancelled, stats } => {
                assert!(!cancelled);
                assert_eq!(stats.skipped, 0);
                hits.sort();
                return hits;
            }
            _ => {}
        }
    }
    panic!("search ended without a final event");
}

#[tokio::test]
async fn selected_search_limits_recursion_and_restores_the_typed_folder() {
    let root = tree(&[
        ("a/sub/one.json", ""),
        ("a/sub/skip.txt", ""),
        ("b/two.json", ""),
        ("c/three.json", ""),
        ("direct;file.json", ""),
        ("other.json", ""),
    ]);
    let mut h = Harness::headless(root.path()).await;
    let panel = PanelId::Left;
    h.app.open_search(panel);
    h.app.on_search(SearchMsg::SelectedOnly(true));
    let dialog = h.app.search.as_ref().unwrap();
    assert!(dialog.selection.is_none());
    assert!(!dialog.selected_only);
    assert_eq!(
        json_hits(&h).await,
        [
            "direct;file.json",
            "one.json",
            "other.json",
            "three.json",
            "two.json"
        ]
    );
    h.app.on_search(SearchMsg::Close);

    h.app.panes[panel.index()].state.selection =
        ["a".into(), "b".into(), "direct;file.json".into()].into();
    h.app.open_search(panel);
    assert!(h.app.search.as_ref().unwrap().selected_only);
    assert_eq!(
        json_hits(&h).await,
        ["direct;file.json", "one.json", "two.json"]
    );
    h.app.on_search(SearchMsg::Depth(Some(0)));
    assert_eq!(json_hits(&h).await, ["direct;file.json"]);
    h.app.on_search(SearchMsg::Depth(None));
    h.app.on_search(SearchMsg::SelectedOnly(false));
    assert_eq!(json_hits(&h).await.len(), 5);
    h.app
        .on_search(SearchMsg::Text(super::Field::Start, "c".into()));
    h.app.on_search(SearchMsg::SelectedOnly(true));
    assert_eq!(json_hits(&h).await.len(), 3);
    h.app.on_search(SearchMsg::SelectedOnly(false));
    assert_eq!(json_hits(&h).await, ["three.json"]);
    h.app.on_search(SearchMsg::Close);
    h.app.panes[panel.index()].state.selection.clear();
    h.app.open_search(panel);
    assert!(h.app.search.as_ref().unwrap().selection.is_none());
}
