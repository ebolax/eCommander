use super::*;
use crate::{
    app::{
        Message,
        harness::{Harness, tree},
        palette::{
            PaletteMsg,
            menu_bar::{self, MenuBarMsg},
        },
        resize::ResizeMsg,
    },
    platform::menu_bar::BarItem,
};
use rc_engine::{ColumnSetSpec, ColumnSetsOutcome, Field, Outcome, PanelId};

fn view_rows(harness: &Harness) -> Vec<BarItem> {
    let entries = crate::app::palette::entries(
        &harness.app.keymap,
        &crate::app::palette::reach::standard(),
        false,
    );
    let index = menu_bar::MENUS
        .iter()
        .position(|menu| menu.id == "view")
        .unwrap();
    menu_bar::build(&harness.app.keymap, &entries, harness.app.resize.sets())
        .remove(index)
        .items
}

fn marks(harness: &Harness) -> Vec<&'static str> {
    harness
        .app
        .menu_checks()
        .into_iter()
        .filter_map(|(id, checked)| checked.then_some(id))
        .collect()
}

async fn reload_sets(harness: &mut Harness) {
    let sets = harness.app.engine.column_sets().await.unwrap();
    harness.send(Message::Resize(ResizeMsg::Sets(sets))).await;
}

async fn create(harness: &mut Harness, name: &str) -> i64 {
    let outcome = harness
        .app
        .engine
        .dispatch(Command::CreateColumnSet {
            name: name.into(),
            spec: ColumnSetSpec::of(&[Field::Name, Field::Size, Field::Created]),
        })
        .await
        .unwrap();
    let Outcome::ColumnSets(outcome) = outcome else {
        panic!("column sets")
    };
    let ColumnSetsOutcome::Saved { id } = *outcome else {
        panic!("saved")
    };
    id
}

#[tokio::test]
async fn view_menu_inserts_sets_after_thumbnails_and_tracks_saved_order_names_and_deletion() {
    let root = tree(&[]);
    let mut harness = Harness::with_db(root.path()).await;
    let z = create(&mut harness, "Zebra").await;
    let a = create(&mut harness, "Alpha & Beta").await;
    reload_sets(&mut harness).await;
    let rows = view_rows(&harness);
    let at = rows
        .iter()
        .position(|item| {
            matches!(
                item,
                BarItem::Entry {
                    id: "view_thumbnails",
                    ..
                }
            )
        })
        .unwrap();
    assert!(
        matches!(rows.get(at + 1), Some(BarItem::Entry { id, text, checked: Some(false) }) if *id == menu_id(z) && text == "Zebra")
    );
    assert!(
        matches!(rows.get(at + 2), Some(BarItem::Entry { id, text, checked: Some(false) }) if *id == menu_id(a) && text == "Alpha && Beta")
    );
    assert_eq!(rows.get(at + 3), Some(&BarItem::Separator));
    harness
        .app
        .engine
        .dispatch(Command::RenameColumnSet {
            id: z,
            name: "Renamed".into(),
        })
        .await
        .unwrap();
    harness
        .app
        .engine
        .dispatch(Command::MoveColumnSet { id: a, position: 0 })
        .await
        .unwrap();
    reload_sets(&mut harness).await;
    let rows = view_rows(&harness);
    assert!(matches!(&rows[at + 1], BarItem::Entry { id, .. } if *id == menu_id(a)));
    assert!(
        matches!(&rows[at + 2], BarItem::Entry { id, text, .. } if *id == menu_id(z) && text == "Renamed")
    );
    for id in [z, a] {
        harness
            .app
            .engine
            .dispatch(Command::DeleteColumnSet { id })
            .await
            .unwrap();
    }
    reload_sets(&mut harness).await;
    let rows = view_rows(&harness);
    assert_eq!(rows.get(at + 1), Some(&BarItem::Separator));
    assert!(
        !rows
            .iter()
            .any(|item| matches!(item, BarItem::Entry { id, .. } if key_id(id).is_some()))
    );
}

#[tokio::test]
async fn native_column_choice_applies_to_active_panel_and_marks_follow_panel_and_standard_views() {
    let root = tree(&[("file.txt", "data")]);
    let mut harness = Harness::with_db(root.path()).await;
    let set = create(&mut harness, "Details").await;
    reload_sets(&mut harness).await;
    harness
        .send(Message::Palette(PaletteMsg::MenuBar(MenuBarMsg::Chosen(
            menu_id(set).into(),
        ))))
        .await;
    assert_eq!(
        harness.app.pane(PanelId::Left).state.mode,
        ListMode::Custom { set }
    );
    assert_eq!(harness.app.pane(PanelId::Right).state.mode, ListMode::Full);
    assert!(marks(&harness).contains(&menu_id(set)));
    assert!(!marks(&harness).contains(&"view_full"));
    harness.press("Tab").await;
    assert!(!marks(&harness).contains(&menu_id(set)));
    assert!(marks(&harness).contains(&"view_full"));
    harness.press("Tab").await;
    assert!(marks(&harness).contains(&menu_id(set)));
    harness.press("Ctrl+F2").await;
    assert!(!marks(&harness).contains(&menu_id(set)));
    assert!(marks(&harness).contains(&"view_full"));
}
