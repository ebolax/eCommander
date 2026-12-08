use super::Guard;
use crate::app::{
    Message,
    search::{Field, SearchMsg},
};
use iced::{
    Element, Font, Pixels, Point, Rectangle, Size,
    advanced::{Layout, Shell, clipboard, layout, mouse, renderer::Headless, text, widget::Tree},
    event::Event,
    keyboard::{
        self, Key, Location, Modifiers,
        key::{Code, Physical},
    },
    widget::text_input,
};
use rc_engine::Keymap;

fn press(modifiers: Modifiers, letter: &str, typed: &str) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Character(letter.into()),
        modified_key: Key::Character(letter.into()),
        physical_key: Physical::Code(Code::KeyF),
        location: Location::Standard,
        modifiers,
        text: Some(typed.into()),
        repeat: false,
    })
}

/// Exercise Iced's real focused input: app-message-only tests cannot see inserted key text.
fn type_events(renderer: &iced::Renderer, map: &Keymap, events: &[Event]) -> Vec<Message> {
    let input = text_input("", "*.js")
        .on_input(|value| Message::Search(SearchMsg::Text(Field::Name, value)));
    let mut element: Element<'_, Message> = Guard::new(input, map).into();
    let mut tree = Tree::new(element.as_widget());
    let node = element.as_widget_mut().layout(
        &mut tree,
        renderer,
        &layout::Limits::new(Size::ZERO, Size::new(400.0, 40.0)),
    );
    type State = iced::widget::text_input::State<<iced::Renderer as text::Renderer>::Paragraph>;
    tree.children[0].state.downcast_mut::<State>().focus();
    let viewport = Rectangle::new(Point::ORIGIN, Size::new(400.0, 40.0));
    let mut messages = Vec::new();
    let mut clipboard = clipboard::Null;
    for event in events {
        if let Event::Keyboard(keyboard::Event::KeyPressed { modifiers, .. }) = event {
            let changed = Event::Keyboard(keyboard::Event::ModifiersChanged(*modifiers));
            element.as_widget_mut().update(
                &mut tree,
                &changed,
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                renderer,
                &mut clipboard,
                &mut Shell::new(&mut messages),
                &viewport,
            );
        }
        let mut shell = Shell::new(&mut messages);
        element.as_widget_mut().update(
            &mut tree,
            event,
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            renderer,
            &mut clipboard,
            &mut shell,
            &viewport,
        );
        assert!(shell.is_event_captured());
    }
    messages
}

#[tokio::test]
async fn assigned_feed_shortcuts_do_not_publish_search_text_edits() {
    let renderer =
        <iced::Renderer as Headless>::new(Font::DEFAULT, Pixels(13.0), Some("tiny-skia"))
            .await
            .expect("software renderer");
    for (binding, modifiers) in [
        ("Meta+f", Modifiers::LOGO),
        // Ctrl+Shift+F belongs to Disconnect; use an available chord for this input test.
        (
            "Ctrl+Shift+Alt+f",
            Modifiers::CTRL | Modifiers::SHIFT | Modifiers::ALT,
        ),
    ] {
        let mut map = Keymap::standard();
        map.assign(binding.parse().unwrap(), "files.feed_to_list")
            .unwrap();
        assert!(type_events(&renderer, &map, &[press(modifiers, "f", "f")]).is_empty());
    }
}

#[tokio::test]
async fn ordinary_text_option_characters_and_editing_shortcuts_still_reach_the_field() {
    let renderer =
        <iced::Renderer as Headless>::new(Font::DEFAULT, Pixels(13.0), Some("tiny-skia"))
            .await
            .expect("software renderer");
    let mut map = Keymap::standard();
    map.assign("Meta+f".parse().unwrap(), "files.feed_to_list")
        .unwrap();
    map.assign("Alt+f".parse().unwrap(), "files.feed_to_list")
        .unwrap();
    for (modifiers, typed, expected) in [
        (Modifiers::empty(), "f", "*.jsf"),
        (Modifiers::ALT, "\u{192}", "*.js\u{192}"),
    ] {
        let messages = type_events(&renderer, &map, &[press(modifiers, "f", typed)]);
        assert!(matches!(messages.as_slice(),
            [Message::Search(SearchMsg::Text(Field::Name, value))] if value == expected));
    }
    let messages = type_events(
        &renderer,
        &map,
        &[
            press(Modifiers::LOGO, "a", "a"),
            press(Modifiers::empty(), "x", "x"),
        ],
    );
    assert!(matches!(messages.as_slice(),
        [Message::Search(SearchMsg::Text(Field::Name, value))] if value == "x"));
}
