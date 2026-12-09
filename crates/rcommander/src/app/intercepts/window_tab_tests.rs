use super::*;
use crate::app::{harness::Harness, window_state::Geometry};
use iced::window;

#[tokio::test]
async fn every_native_window_has_an_uncaptured_tab_fallback() {
    let (_root, mut harness) = Harness::temp().await;
    harness.app.dialog_windows.own = true;
    for kind in DialogWindow::ALL {
        if kind.has_answer_cursor() {
            continue; // These already move their selected answer synchronously.
        }
        let id = window::Id::unique();
        harness
            .app
            .dialog_windows
            .opened(kind, id, Geometry::default());
        harness.app.dialog_windows.focus(id, true);
        for (key, expected) in [("Tab", false), ("Shift+Tab", true)] {
            assert!(
                matches!(
                    harness.app.apply(Message::Key(key.parse().expect("Tab chord"))).as_slice(),
                    [Effect::WalkFields { back, .. }] if *back == expected
                ),
                "{kind:?}: {key}"
            );
        }
        // A widget's captured Tab and modified shortcuts never trigger the fallback.
        for message in [
            Message::KeyCaptured("Tab".parse().expect("Tab chord")),
            Message::Key("Ctrl+Tab".parse().expect("Ctrl+Tab chord")),
            Message::Key("ArrowRight".parse().expect("arrow chord")),
        ] {
            assert!(
                !harness
                    .app
                    .apply(message)
                    .iter()
                    .any(|e| matches!(e, Effect::WalkFields { .. }))
            );
        }
    }
    // Ordinary Tab in the main window remains the panel-switching command.
    harness.app.dialog_windows.focus(window::Id::unique(), true);
    assert!(
        !harness
            .app
            .apply(Message::Key("Tab".parse().expect("Tab chord")))
            .iter()
            .any(|e| matches!(e, Effect::WalkFields { .. }))
    );
}
