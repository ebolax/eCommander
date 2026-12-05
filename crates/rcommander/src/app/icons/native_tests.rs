use super::*;

#[test]
#[ignore = "requires IconServices access; the command sandbox returns identical placeholder icons"]
fn appkit_icons_load_on_a_worker_as_retina_rgba() {
    // Exercise the provider on the same kind of background thread used by Loader, without
    // creating a window or requiring an Iced runtime.
    let result = std::thread::spawn(|| {
        let folder = Provider.load(&IconKey::Folder).expect("native folder icon");
        let app = Provider
            .load(&IconKey::File(
                "/System/Library/CoreServices/Finder.app".into(),
            ))
            .expect("Finder application icon");
        let document = Provider
            .load(&IconKey::Ext("txt".into()))
            .expect("document type icon");
        for icon in [&folder, &app, &document] {
            assert_eq!((icon.width, icon.height), (32, 32));
            assert_eq!(icon.pixels.len(), 32 * 32 * 4);
            assert!(icon.pixels.chunks_exact(4).any(|pixel| pixel[3] > 0));
            assert!(icon.pixels.chunks_exact(4).any(|pixel| pixel[3] == 0));
        }
        assert!(
            folder.pixels != app.pixels,
            "folder and application icons must differ"
        );
    })
    .join();
    assert!(result.is_ok(), "native provider worker failed: {result:?}");
}
