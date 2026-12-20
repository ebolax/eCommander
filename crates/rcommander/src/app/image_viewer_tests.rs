use super::*;
use crate::app::harness::{Harness, tree};
use rc_engine::{
    Command,
    settings::{INTERNAL_IMAGES_KEY, stored_bool},
};

#[tokio::test]
async fn enter_is_opt_in_and_the_explicit_command_is_always_available() {
    let db = rc_db::Db::open_in_memory().await.unwrap();
    assert!(!stored_bool(&db, INTERNAL_IMAGES_KEY).await);
    let root = tree(&[("photo.JPG", "test")]);
    let mut h = Harness::on_db(root.path(), db.clone()).await;
    assert!(h.app.pane(h.app.active).on_parent());
    h.app.run_internal_row("cm_openimageinternal");
    assert!(h.app.image_viewer.id().is_none());
    h.press("ArrowDown").await;
    let enter = || Message::Key("Enter".parse().unwrap());
    let effects = h.app.apply(enter());
    assert!(
        matches!(effects.as_slice(), [Effect::Dispatch(_, commands)] if matches!(commands.as_slice(), [Command::OpenFile { .. }]))
    );
    assert!(h.app.image_viewer.id().is_none());
    assert!(
        !h.app
            .keymap
            .bindings()
            .iter()
            .any(|row| row.name == "file.open_image_internal")
    );
    h.app.run_internal_row("cm_openimageinternal");
    let first = h.app.image_viewer.id().unwrap();
    db.set(INTERNAL_IMAGES_KEY, &true).await.unwrap();
    h.press("Enter").await;
    let id = h.app.image_viewer.id().unwrap();
    assert_ne!(first, id);
    h.app.update_image(first, Action::Close);
    assert_eq!(h.app.image_viewer.id(), Some(id));
    let _ = h.app.window_view(id);
    for (key, zoom) in [("+", STEP), ("-", 1.), ("+", STEP), ("0", 1.)] {
        h.app
            .apply(pressed(id, keyboard::Key::Character(key.into())));
        assert_eq!(h.app.image_viewer.window(id).unwrap().zoom, zoom);
    }
    h.app.apply(pressed(
        id,
        keyboard::Key::Named(keyboard::key::Named::Escape),
    ));
    assert!(h.app.image_viewer.id().is_none());
}

fn pressed(id: window::Id, key: keyboard::Key) -> Message {
    input(
        id,
        Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::default(),
            text: None,
            repeat: false,
        }),
    )
    .unwrap()
}

#[tokio::test]
async fn double_click_uses_the_clicked_panel_and_row_and_observes_live_changes() {
    let left = tree(&[("other.png", "")]);
    let right = tree(&[("a.png", ""), ("b.JpG", "")]);
    let db = rc_db::Db::open_in_memory().await.unwrap();
    let mut h = Harness::open_on_db(left.path(), right.path(), db.clone()).await;
    let panel = rc_engine::PanelId::Right;
    let pane = h.app.pane(panel);
    let row = pane.state.index_of("b.JpG").unwrap() + usize::from(pane.has_parent_row());
    db.set(INTERNAL_IMAGES_KEY, &true).await.unwrap();
    h.send(Message::Open(panel, row)).await;
    assert_eq!(h.app.active, panel);
    assert_eq!(h.app.pane(panel).cursor_row(), row);
    let id = h.app.image_viewer.id().unwrap();
    assert_eq!(h.app.image_viewer.window(id).unwrap().title, "b.JpG");
    h.app.update_image(id, Action::Close);
    db.set(INTERNAL_IMAGES_KEY, &false).await.unwrap();
    h.app.run_internal_row("cm_openimageinternal");
    assert!(h.app.image_viewer.id().is_some());
}

#[tokio::test]
async fn non_images_and_folders_keep_their_normal_open_action() {
    for name in ["readme.txt", "folder.jpg/"] {
        let root = tree(&[(name, "")]);
        let db = rc_db::Db::open_in_memory().await.unwrap();
        db.set(INTERNAL_IMAGES_KEY, &true).await.unwrap();
        let mut h = Harness::on_db(root.path(), db).await;
        h.press("ArrowDown").await;
        assert!(!h.app.pane(h.app.active).on_parent());
        let effects = h.app.apply(Message::Key("Enter".parse().unwrap()));
        assert!(matches!(effects.as_slice(), [Effect::Dispatch(_, _)]));
        h.app.run_internal_row("cm_openimageinternal");
        assert!(h.app.image_viewer.id().is_none());
    }
}

#[tokio::test]
async fn reads_pixels_through_the_panel_backend_and_rejects_bad_data() {
    let root = tree(&[]);
    image::RgbaImage::new(5, 3)
        .save(root.path().join("a.png"))
        .unwrap();
    let h = Harness::headless(root.path()).await;
    let path = h.app.pane(h.app.active).state.path.join("a.png");
    let photo = load(h.app.engine().clone(), path).await.unwrap();
    assert_eq!(photo.size, Size::new(5., 3.));
    assert!(decode(b"not an image").is_err());
}

#[test]
fn fit_centers_both_orientations_and_zoom_limits_panning() {
    let viewport = Size::new(600., 400.);
    let small = Size::new(20., 10.);
    let (native, _) = placement(small, viewport, 1., Vector::ZERO);
    assert_eq!(native, Rectangle::new(Point::new(290., 195.), small));
    let (enlarged, _) = placement(small, viewport, 2., Vector::ZERO);
    assert_eq!(enlarged.size(), Size::new(40., 20.));
    let (wide, _) = placement(Size::new(1200., 600.), viewport, 1., Vector::ZERO);
    assert_eq!(
        wide,
        Rectangle::new(Point::new(0., 50.), Size::new(600., 300.))
    );
    let (tall, _) = placement(Size::new(500., 1000.), viewport, 1., Vector::ZERO);
    assert_eq!(
        tall,
        Rectangle::new(Point::new(200., 0.), Size::new(200., 400.))
    );
    let (zoomed, _) = placement(
        Size::new(1200., 600.),
        viewport,
        2.,
        Vector::new(900., -900.),
    );
    assert_eq!(
        zoomed,
        Rectangle::new(Point::new(0., -200.), Size::new(1200., 600.))
    );
}

#[tokio::test]
async fn viewer_steps_in_folder_order_without_moving_the_panel_or_reusing_old_results() {
    use keyboard::key::Named::{ArrowDown, ArrowUp, PageDown, PageUp};
    let left = tree(&[("other.jpg", "")]);
    let right = tree(&[
        ("a.png", ""),
        ("b.txt", ""),
        ("c.JpG", ""),
        ("d.webp", ""),
        ("folder.png/", ""),
    ]);
    let db = rc_db::Db::open_in_memory().await.unwrap();
    db.set(INTERNAL_IMAGES_KEY, &true).await.unwrap();
    let mut h = Harness::open_on_db(left.path(), right.path(), db).await;
    let panel = PanelId::Right;
    let pane = h.app.pane(panel);
    let row = pane.state.index_of("c.JpG").unwrap() + usize::from(pane.has_parent_row());
    h.send(Message::Open(panel, row)).await;
    let id = h.app.image_viewer.id().unwrap();
    let first = h.app.image_viewer.window(id).unwrap().request;
    h.app.update_image(id, Action::Zoom(2.));
    for (key, name) in [
        (PageUp, "a.png"),
        (ArrowUp, "a.png"),
        (ArrowDown, "c.JpG"),
        (PageDown, "d.webp"),
        (ArrowDown, "d.webp"),
        (ArrowUp, "c.JpG"),
    ] {
        h.app.apply(pressed(id, keyboard::Key::Named(key)));
        let viewer = h.app.image_viewer.window(id).unwrap();
        assert_eq!(viewer.title, name);
        assert_eq!(viewer.previous.is_some(), name != "a.png");
        assert_eq!(viewer.next.is_some(), name != "d.webp");
        assert_eq!(viewer.zoom, 1.);
        assert_eq!(h.app.pane(panel).cursor_row(), row);
    }
    h.app
        .update_image(id, Action::Loaded(first, Err("image_broken")));
    assert!(h.app.image_viewer.window(id).unwrap().content.is_none());
}

#[tokio::test]
async fn listing_a_search_results_folder_keeps_the_source_panel_unchanged() {
    let root = tree(&[("sub/a.jpg", ""), ("sub/b.png", ""), ("other.png", "")]);
    let h = Harness::headless(root.path()).await;
    let state = &h.app.pane(h.app.active).state;
    let dir = state.path.join("sub");
    let entries = h
        .app
        .engine()
        .image_folder(&dir, state.sort, state.show_hidden)
        .await
        .unwrap();
    assert_eq!(
        entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        ["a.jpg", "b.png"]
    );
    assert_eq!(h.app.engine().panel(h.app.active).path, state.path);
}

#[tokio::test]
async fn navigation_and_zoom_wrap_as_groups_at_the_minimum_window_width() {
    use iced::{
        Font, Pixels,
        advanced::{layout, renderer::Headless, widget::Tree},
    };
    let renderer = <iced::Renderer as Headless>::new(Font::DEFAULT, Pixels(13.), Some("tiny-skia"))
        .await
        .unwrap();
    let root = tree(&[("only.png", "")]);
    let mut h = Harness::headless(root.path()).await;
    h.press("ArrowDown").await;
    h.app.open_current_image();
    let viewer = h.app.image_viewer.current.as_ref().unwrap();
    assert!(viewer.previous.is_none() && viewer.next.is_none());
    for width in [420., 960.] {
        let mut view = viewer.view();
        let mut tree = Tree::new(view.as_widget());
        let limits = layout::Limits::new(Size::ZERO, Size::new(width, 240.));
        let node = view.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let controls = &node.children()[1].children()[0];
        let groups = &controls.children()[0];
        let nav = &groups.children()[0];
        let zoom = &groups.children()[1];
        assert_eq!(nav.children().len(), 2);
        assert_eq!(zoom.bounds().y > nav.bounds().y, width == 420.);
        for group in [nav, zoom] {
            assert!(group.bounds().x + group.size().width <= groups.size().width);
        }
        let close = controls.children()[1].bounds();
        assert!(close.x + close.width <= width);
    }
}
