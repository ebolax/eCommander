use super::*;
use crate::app::{
    Message,
    file_ops::FileOpsMsg,
    harness::{Harness, tree},
};

#[tokio::test]
async fn image_paste_uses_the_requested_panel_preserves_alpha_and_numbers_duplicates() {
    let left = tree(&[]);
    let right = tree(&[]);
    let mut harness = Harness::open(left.path(), right.path()).await;
    let panel = PanelId::Right;

    for (name, red) in [("Clipboard.png", 12), ("Clipboard (2).png", 99)] {
        let pixel = image::Rgba([red, 34, 56, 128]);
        let image = image::RgbaImage::from_pixel(2, 1, pixel);
        let paste = stage(Content::Image(image.into())).unwrap();
        queue_paste(&mut harness, panel, paste, name).await;
        assert_eq!(
            image::open(right.path().join(name)).unwrap().to_rgba8()[(1, 0)],
            pixel
        );
    }
    assert_eq!(
        image::open(right.path().join("Clipboard.png"))
            .unwrap()
            .to_rgba8()[(0, 0)][0],
        12
    );
    assert!(!left.path().join("Clipboard.png").exists());
}

#[tokio::test]
async fn changed_destination_cancels_paste_and_removes_the_staged_image() {
    let left = tree(&[]);
    let right = tree(&[]);
    let mut harness = Harness::open(left.path(), right.path()).await;
    let previous = harness.app.pane(PanelId::Right).state.path.clone();
    let paste = stage(Content::Image(image::DynamicImage::new_rgba8(1, 1))).unwrap();
    let Paste::Staged(source, _) = &paste else {
        panic!()
    };
    let source = source.clone();
    assert!(source.exists());
    assert!(
        harness
            .app
            .pasted(PanelId::Left, previous, Ok(Some(paste)))
            .is_empty()
    );
    assert!(!source.exists());
}

async fn queue_paste(harness: &mut Harness, panel: PanelId, paste: Paste, name: &str) {
    let folder = harness.app.pane(panel).state.path.clone();
    let Paste::Staged(source, _) = &paste else {
        panic!()
    };
    let source = source.clone();
    let effects = harness.app.pasted(panel, folder, Ok(Some(paste)));
    let submit = effects
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Ops(submit) => Some(submit),
            _ => None,
        })
        .expect("paste queues a copy");
    let submitted = submit.run(harness.app.engine.clone()).await;
    for job in submitted.result.as_ref().unwrap() {
        let done = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            harness.app.engine.ops().wait(job.id),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(done.state, rc_engine::JobState::Completed, "{done:?}");
    }
    harness
        .send(Message::FileOps(FileOpsMsg::Submitted(Box::new(submitted))))
        .await;
    assert!(!source.exists());
    assert!(
        harness
            .app
            .pane(panel)
            .entries()
            .iter()
            .any(|entry| entry.name == name)
    );
}

#[tokio::test]
async fn text_paste_preserves_utf8_whitespace_and_existing_files() {
    let left = tree(&[]);
    let right = tree(&[]);
    let mut harness = Harness::open(left.path(), right.path()).await;
    let text = "  T\u{fc}rk\u{e7}e: \u{130}\u{11f}\u{131}r\r\nsecond line\n  ";
    for (name, value) in [("Clipboard.txt", text), ("Clipboard (2).txt", "another")] {
        let paste = stage(Content::Text(value.into())).unwrap();
        queue_paste(&mut harness, PanelId::Left, paste, name).await;
        assert_eq!(
            std::fs::read(left.path().join(name)).unwrap(),
            value.as_bytes()
        );
    }
    assert_eq!(
        std::fs::read_to_string(left.path().join("Clipboard.txt")).unwrap(),
        text
    );
}
