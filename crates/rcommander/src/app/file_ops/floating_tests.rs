use super::*;
use crate::app::file_ops::tests::active_copies;
use iced::{
    Font, Pixels,
    advanced::{clipboard, renderer::Headless},
    widget::Space,
};
use rc_engine::PanelId;

fn pointer(
    element: &mut Element<'_, Message>,
    tree: &mut Tree,
    node: &geometry::Node,
    renderer: &Renderer,
    event: mouse::Event,
    point: Point,
) -> (bool, Vec<Message>) {
    let mut messages = Vec::new();
    let mut shell = Shell::new(&mut messages);
    element.as_widget_mut().update(
        tree,
        &Event::Mouse(event),
        Layout::new(node),
        mouse::Cursor::Available(point),
        renderer,
        &mut clipboard::Null,
        &mut shell,
        &node.bounds(),
    );
    (shell.is_event_captured(), messages)
}

#[tokio::test]
async fn embedded_operations_do_not_take_the_panel_keys_or_hide_each_other() {
    let (_root, mut h, _) = active_copies().await;
    h.app.dialog_windows.own = false;
    assert!(h.app.wanted_windows().is_empty());
    assert!(!h.app.dialog_open());
    assert!(!h.app.file_ops_blocks_panel());
    h.press("Tab").await;
    assert_eq!(h.app.active, PanelId::Right);
    h.press("Tab").await;
    h.press("ArrowDown").await;
    for key in ["F5", "F6"] {
        h.press(key).await;
        assert!(h.app.file_ops.dialog.is_some());
        assert!(h.app.file_ops_blocks_panel());
        h.send(wrap(FileOpsMsg::Close)).await;
    }
    h.send(wrap(FileOpsMsg::Background(1001))).await;
    assert!(!h.app.file_ops.jobs.get(1001).unwrap().foreground);
    assert!(h.app.file_ops.jobs.get(1002).unwrap().foreground);
    h.send(wrap(FileOpsMsg::Foreground(1001))).await;
    assert_eq!(h.app.file_ops.jobs.foreground_jobs().count(), 2);
    for id in [1001, 1002] {
        for action in [
            FileOpsMsg::Pause(id),
            FileOpsMsg::Resume(id),
            FileOpsMsg::Abort(id),
        ] {
            let effects = h.app.on_file_ops(action);
            let [Effect::Dispatch(_, commands)] = effects.as_slice() else {
                panic!("missing controls")
            };
            assert!(
                matches!(commands.as_slice(),[rc_engine::Command::OpsPause{job}|rc_engine::Command::OpsResume{job}|rc_engine::Command::OpsCancel{job}] if *job==id)
            );
        }
    }
}

#[tokio::test]
async fn dragging_raises_only_the_hit_card_and_blocks_pointer_events_below_it() {
    let (_root, mut h, _) = active_copies().await;
    h.app.dialog_windows.own = false;
    let mut renderer = <Renderer as Headless>::new(Font::DEFAULT, Pixels(13.0), Some("tiny-skia"))
        .await
        .unwrap();
    let mut element = h.app.floating_progress(
        Space::new().width(Length::Fill).height(Length::Fill).into(),
        theme::tokens(false),
    );
    let mut tree = Tree::new(element.as_widget());
    let size = Size::new(1050.0, 780.0);
    let limits = geometry::Limits::new(Size::ZERO, size);
    let node = element
        .as_widget_mut()
        .layout(&mut tree, &renderer, &limits);
    let cards = node.children()[1].children();
    assert_eq!(cards.len(), 2);
    let first = cards[0].bounds();
    let second = cards[1].bounds();
    assert!(!first.intersects(&second));
    let press = mouse::Event::ButtonPressed(mouse::Button::Left);
    let release = mouse::Event::ButtonReleased(mouse::Button::Left);
    assert!(
        !pointer(
            &mut element,
            &mut tree,
            &node,
            &renderer,
            press,
            Point::new(2., 2.)
        )
        .0
    );
    let offset = Vector::new(50., 15.);
    let start = first.position() + offset;
    assert!(pointer(&mut element, &mut tree, &node, &renderer, press, start).0);
    let point = second.position() + offset + Vector::new(-60., -54.);
    assert!(
        pointer(
            &mut element,
            &mut tree,
            &node,
            &renderer,
            mouse::Event::CursorMoved { position: point },
            point
        )
        .0
    );
    let node = element
        .as_widget_mut()
        .layout(&mut tree, &renderer, &limits);
    assert!(pointer(&mut element, &mut tree, &node, &renderer, release, point).0);
    let cards = node.children()[1].children();
    assert_eq!(cards[0].bounds().position(), point - offset);
    assert_eq!(cards[1].bounds(), second);
    let state = tree.children[1].state.downcast_ref::<State>();
    assert_eq!(state.slots.last().unwrap().id, 1001);
    assert!(state.drag.is_none());
    element.as_widget().draw(
        &tree,
        &mut renderer,
        &Theme::Light,
        &renderer::Style::default(),
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &node.bounds(),
    );
    let close = Point::new(first.width - 24., 18.) + (cards[0].bounds().position() - Point::ORIGIN);
    pointer(&mut element, &mut tree, &node, &renderer, press, close);
    let (_, messages) = pointer(&mut element, &mut tree, &node, &renderer, release, close);
    assert!(matches!(
        messages.as_slice(),
        [Message::FileOps(FileOpsMsg::Background(1001))]
    ));
    // A press on the exposed part of the lower title raises it without moving it.
    let exposed = second.position() + Vector::new(second.width - 48., 16.);
    pointer(&mut element, &mut tree, &node, &renderer, press, exposed);
    pointer(&mut element, &mut tree, &node, &renderer, release, exposed);
    let state = tree.children[1].state.downcast_ref::<State>();
    assert_eq!(state.slots.last().unwrap().id, 1002);
    assert_eq!(
        state.slots.last().unwrap().position,
        Some(second.position())
    );
    let small = Size::new(640., 400.);
    let resized = element.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &geometry::Limits::new(Size::ZERO, small),
    );
    for child in resized.children()[1].children() {
        let b = child.bounds();
        assert!(
            b.x >= 0.
                && b.y >= 0.
                && b.x + b.width <= small.width
                && b.y + b.height <= small.height
        );
    }
}

#[test]
fn card_identity_survives_reordering_and_a_finished_neighbour() {
    let mut state = State::default();
    state.sync(&[7, 8, 9]);
    state.raise(1);
    let p = Point::new(180., 72.);
    state.slots.last_mut().unwrap().position = Some(p);
    state.sync(&[9, 8]);
    assert_eq!(state.focused, Some(8));
    let top = state.slots.last().unwrap();
    assert_eq!((top.id, top.index, top.position), (8, 1, Some(p)));
    state.drag = Some((8, Vector::ZERO));
    state.sync(&[9]);
    assert!(state.focused.is_none() && state.drag.is_none());
    assert_eq!(state.slots[0].id, 9);
}

#[test]
fn smaller_windows_stagger_the_headers_and_clamp_dragged_cards() {
    let mut state = State::default();
    state.sync(&[7, 8, 9]);
    let size = Size::new(640., 400.);
    let mut nodes = [(); 3].map(|_| geometry::Node::new(Size::new(560., 264.)));
    state.place(size, &mut nodes);
    for (i, node) in nodes.iter().enumerate() {
        for prior in &nodes[..i] {
            assert_ne!(prior.bounds().position(), node.bounds().position());
        }
    }
    state.slots[0].position = Some(Point::new(-900., 1000.));
    state.place(size, &mut nodes);
    assert_eq!(
        nodes[0].bounds().position(),
        Point::new(EDGE, size.height - 264. - EDGE)
    );
}
