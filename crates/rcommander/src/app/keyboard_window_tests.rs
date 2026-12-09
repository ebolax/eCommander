//! Two window roots in one traversal reproduce global widget operations over multiple windows.
use super::probe::Screen;
use super::*;
use crate::theme::{self, layout};
use iced::{
    keyboard::key::Named,
    widget::{column, container, row},
};

fn tab_in(screen: &mut Screen<'_>, scope: &'static str, back: bool) {
    let survey = Survey {
        back,
        cards: Cards::default(),
        fields: Vec::new(),
        focused: None,
    };
    let mut scoped = operation::scope(Id::new(scope), survey);
    screen.run(&mut scoped);
    if let Outcome::Chain(mut next) = scoped.finish() {
        screen.run(next.as_mut());
    }
}

fn focused_in_question(screen: &mut Screen<'_>) -> Option<Id> {
    let mut focused = operation::scope(
        Id::new("question"),
        Focused {
            cards: Cards::default(),
            found: None,
        },
    );
    {
        let mut blind = operation::black_box::<Option<Id>, ()>(&mut focused);
        screen.run(&mut blind);
    }
    match focused.finish() {
        Outcome::Some(id) => id,
        _ => None,
    }
}

#[tokio::test]
async fn overwrite_keyboard_focus_and_tab_stay_in_question_with_progress_open() {
    for progress_last in [false, true] {
        let tokens = theme::tokens(true);
        let question = container(layout::window_body(
            column![
                layout::secondary_button_id("Overwrite", Some(Message::ToggleHidden), "overwrite"),
                layout::secondary_button_id("Skip", Some(Message::Press), "skip"),
            ],
            tokens,
        ))
        .id("question");
        let progress = container(layout::window_body(
            layout::secondary_button_id(
                "Pause",
                Some(Message::Resize(crate::app::resize::ResizeMsg::Area(
                    iced::Size::ZERO,
                ))),
                "pause",
            ),
            tokens,
        ))
        .id("progress");
        let content = if progress_last {
            row![question, progress]
        } else {
            row![progress, question]
        };
        let mut screen = Screen::new(content.into()).await;
        screen.focus("pause");
        // A native window raise alone leaves this behind. Explicit widget focus fixes it.
        screen.focus("overwrite");
        let (messages, taken) = screen.press(Named::Enter);
        assert!(taken);
        assert!(matches!(messages.as_slice(), [Message::ToggleHidden]));
        tab_in(&mut screen, "question", false);
        let (messages, taken) = screen.press(Named::Enter);
        assert!(taken);
        assert!(matches!(messages.as_slice(), [Message::Press]));
        tab_in(&mut screen, "question", false);
        let (messages, _) = screen.press(Named::Enter);
        assert!(matches!(messages.as_slice(), [Message::ToggleHidden]));
        tab_in(&mut screen, "question", true);
        let (messages, _) = screen.press(Named::Space);
        assert!(matches!(messages.as_slice(), [Message::Press]));
        // Selecting progress transfers keyboard control there; the waiting question does not
        // force its controls back into the Tab walk.
        screen.focus("pause");
        tab_in(&mut screen, "progress", false);
        let (messages, taken) = screen.press(Named::Enter);
        assert!(taken);
        assert!(matches!(messages.as_slice(), [Message::Resize(_)]));
        screen.focus("overwrite");
        let (messages, _) = screen.press(Named::Enter);
        assert!(matches!(messages.as_slice(), [Message::ToggleHidden]));
    }
}

#[tokio::test]
async fn modal_background_scope_blocks_mouse_keyboard_and_button_activation() {
    let tokens = theme::tokens(true);
    let background = layout::window_body(
        layout::secondary_button_id("Pause", Some(Message::Press), "pause"),
        tokens,
    );
    let scope = crate::theme::mnemonic::Scope::new(background).blocked(true);
    let mut screen = Screen::in_scope(scope).await;
    // Even an already-focused background control cannot act while the modal question waits.
    screen.focus("pause");
    for key in [Named::Enter, Named::Space, Named::Tab] {
        let (messages, captured) = screen.press(key);
        assert!(captured);
        assert!(messages.is_empty());
    }
    assert!(screen.click("Pause").is_empty());
}

#[tokio::test]
async fn progress_tab_walks_all_three_icon_buttons_in_both_directions() {
    use crate::theme::icon::Icon;
    let body = layout::window_body(
        layout::button_row(
            None,
            [
                layout::secondary_icon_button(Icon::Pause, "Pause", Some(Message::ToggleHidden)),
                layout::secondary_icon_button(Icon::Background, "Background", Some(Message::Press)),
                layout::secondary_icon_button(Icon::Close, "Cancel", Some(Message::ToggleHidden)),
            ],
            [],
        ),
        theme::tokens(true),
    );
    let mut screen = Screen::new(container(body).id("progress").into()).await;
    for index in [0, 1, 2, 0] {
        tab_in(&mut screen, "progress", false);
        assert_eq!(screen.at(), Some(index));
        let (messages, captured) = screen.press(Named::Enter);
        assert!(captured);
        assert_eq!(messages.len(), 1);
        assert_eq!(matches!(messages[0], Message::Press), index == 1);
    }
    for index in [2, 1, 0, 2] {
        tab_in(&mut screen, "progress", true);
        assert_eq!(screen.at(), Some(index));
        let (messages, captured) = screen.press(Named::Space);
        assert!(captured);
        assert_eq!(messages.len(), 1);
        assert_eq!(matches!(messages[0], Message::Press), index == 1);
    }
}

#[tokio::test]
async fn question_arrows_walk_only_enabled_buttons_and_preserve_text_focus() {
    let question = container(layout::window_body(
        column![
            layout::secondary_button_id("Overwrite", Some(Message::ToggleHidden), "overwrite"),
            iced::widget::text_input("Rename", "name.txt").id("rename"),
            layout::secondary_button_id("Disabled", None, "disabled"),
            layout::secondary_button_id("Skip", Some(Message::Press), "skip"),
        ],
        theme::tokens(true),
    ))
    .id("question");
    let background = container(layout::window_body(
        layout::secondary_button_id("Pause", Some(Message::Press), "pause"),
        theme::tokens(true),
    ))
    .id("progress");
    let mut screen = Screen::new(row![question, background].into()).await;
    screen.focus("overwrite");
    use buttons::Direction;
    for (key, direction, start, expected) in [
        (Named::ArrowDown, Direction::Down, "overwrite", "skip"),
        (Named::ArrowUp, Direction::Up, "skip", "overwrite"),
    ] {
        screen.focus(start);
        let (messages, captured) = screen.press(key);
        assert!(messages.is_empty());
        assert!(!captured);
        {
            let mut survey =
                operation::scope(Id::new("question"), buttons::Buttons::new(direction));
            screen.run(&mut survey);
            let Outcome::Chain(mut next) = survey.finish() else {
                panic!("button walk must select a button");
            };
            screen.run(next.as_mut());
            assert_eq!(focused_in_question(&mut screen), Some(Id::new(expected)));
        }
    }
    let (messages, captured) = screen.press(Named::Enter);
    assert!(captured);
    assert!(matches!(messages.as_slice(), [Message::ToggleHidden]));
    // Tab still reaches the rename field; arrows must leave its cursor there.
    tab_in(&mut screen, "question", false);
    assert_eq!(focused_in_question(&mut screen), Some(Id::new("rename")));
    for direction in [
        Direction::Left,
        Direction::Right,
        Direction::Up,
        Direction::Down,
    ] {
        let mut survey = operation::scope(Id::new("question"), buttons::Buttons::new(direction));
        screen.run(&mut survey);
        assert!(matches!(survey.finish(), Outcome::None));
        assert_eq!(focused_in_question(&mut screen), Some(Id::new("rename")));
    }
}

#[tokio::test]
async fn question_arrows_follow_button_geometry_while_tab_keeps_reading_order() {
    use buttons::Direction;
    let button = |label, id| {
        container(layout::secondary_button_id(label, Some(Message::Press), id)).width(120)
    };
    let body = column![
        row![
            button("Overwrite", "a"),
            button("Skip", "b"),
            button("Rename", "c")
        ]
        .spacing(20),
        row![
            button("Overwrite all", "d"),
            button("Skip all", "e"),
            button("Compare", "f")
        ]
        .spacing(20),
        row![
            button("Older", "g"),
            button("Cancel", "h"),
            button("Other", "i")
        ]
        .spacing(20),
    ]
    .spacing(20);
    let mut screen = Screen::new(
        container(layout::window_body(body, theme::tokens(true)))
            .id("question")
            .into(),
    )
    .await;
    for (direction, expected) in [
        (Direction::Left, "d"),
        (Direction::Right, "f"),
        (Direction::Up, "b"),
        (Direction::Down, "h"),
    ] {
        screen.focus("e");
        let mut survey = operation::scope(Id::new("question"), buttons::Buttons::new(direction));
        screen.run(&mut survey);
        let Outcome::Chain(mut next) = survey.finish() else {
            panic!("directional neighbor")
        };
        screen.run(next.as_mut());
        assert_eq!(focused_in_question(&mut screen), Some(Id::new(expected)));
        let (messages, captured) = screen.press(Named::Enter);
        assert!(captured);
        assert!(matches!(messages.as_slice(), [Message::Press]));
    }
    for direction in [Direction::Left, Direction::Up] {
        screen.focus("a");
        let mut survey = operation::scope(Id::new("question"), buttons::Buttons::new(direction));
        screen.run(&mut survey);
        assert!(matches!(survey.finish(), Outcome::None));
        assert_eq!(focused_in_question(&mut screen), Some(Id::new("a")));
    }
    screen.focus("e");
    tab_in(&mut screen, "question", false);
    assert_eq!(focused_in_question(&mut screen), Some(Id::new("f")));
    tab_in(&mut screen, "question", false);
    assert_eq!(focused_in_question(&mut screen), Some(Id::new("g")));
}
