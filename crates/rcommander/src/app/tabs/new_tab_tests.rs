//! The empty strip beside the tabs, clicked without a window (RC-080-24).

use rc_engine::PanelId;

use crate::app::{Message, harness::Harness, tabs::TabsMessage};

/// A double click on the empty strip beside a panel's tabs opens a new tab of that panel's
/// folder, as the key `tabs.open` does (RC-010-03).
#[tokio::test]
async fn a_double_click_beside_the_tabs_opens_a_new_tab() {
    let (_root, mut harness) = Harness::temp().await;
    let engine = harness.app.engine().clone();
    let before = engine.tabs(PanelId::Left).len();
    harness
        .send(Message::Tabs(TabsMessage::NewTab(PanelId::Left)))
        .await;
    assert_eq!(
        engine.tabs(PanelId::Left).len(),
        before + 1,
        "the strip's double click opened no tab"
    );
}

/// The strip belongs to the panel it is drawn under: a double click on the other panel's strip
/// opens the tab there, not in the panel that had the keyboard.
#[tokio::test]
async fn a_double_click_opens_the_tab_in_the_panel_it_was_on() {
    let (_root, mut harness) = Harness::temp().await;
    let engine = harness.app.engine().clone();
    assert_eq!(
        harness.app.active,
        PanelId::Left,
        "the start's active panel"
    );
    let left = engine.tabs(PanelId::Left).len();
    let right = engine.tabs(PanelId::Right).len();
    harness
        .send(Message::Tabs(TabsMessage::NewTab(PanelId::Right)))
        .await;
    assert_eq!(engine.tabs(PanelId::Right).len(), right + 1);
    assert_eq!(
        engine.tabs(PanelId::Left).len(),
        left,
        "the other panel grew"
    );
    // The panel whose strip was clicked has the keyboard now.
    assert_eq!(harness.app.active, PanelId::Right);
}
