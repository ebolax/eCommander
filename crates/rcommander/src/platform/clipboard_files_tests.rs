use std::cell::Cell;

use super::*;

fn remembered(cut: bool) -> Mutex<Option<OwnedFiles>> {
    Mutex::new(Some(OwnedFiles {
        generation: 7,
        files: ClipboardFiles {
            paths: vec![PathBuf::from("/tmp/folder/file.txt")],
            cut,
        },
    }))
}

#[test]
fn own_copies_paste_repeatedly_without_importing_native_file_urls() {
    let own = remembered(false);
    for _ in 0..3 {
        let files =
            read_current(&own, || 7, || panic!("own URLs must not be imported again")).unwrap();
        assert_eq!(files.paths, [PathBuf::from("/tmp/folder/file.txt")]);
        assert!(!files.cut);
    }
}

#[test]
fn a_cut_moves_once_then_subsequent_pastes_copy() {
    let own = remembered(true);
    assert!(
        read_current(&own, || 7, || panic!("native read"))
            .unwrap()
            .cut
    );
    assert!(
        !read_current(&own, || 7, || panic!("native read"))
            .unwrap()
            .cut
    );
}

#[test]
fn a_foreign_copy_of_the_same_paths_invalidates_the_previous_cut() {
    let own = remembered(true);
    let imported = Cell::new(false);
    let files = read_current(
        &own,
        || 8,
        || {
            imported.set(true);
            Some(vec![PathBuf::from("/tmp/folder/file.txt")])
        },
    )
    .unwrap();
    assert!(imported.get());
    assert!(
        !files.cut,
        "a Finder copy must not inherit this process's old cut"
    );
    assert!(own.lock_or_recover("test.clipboard").is_none());
}

#[test]
fn replacing_files_with_text_or_an_empty_clipboard_cannot_paste_stale_paths() {
    for external in [None, Some(Vec::new())] {
        let own = remembered(false);
        assert!(read_current(&own, || 8, || external).is_none());
        assert!(own.lock_or_recover("test.clipboard").is_none());
    }
}

#[test]
fn an_ownership_change_during_lookup_uses_the_foreign_clipboard() {
    let own = remembered(true);
    let count = Cell::new(7);
    let files = read_current(
        &own,
        || {
            let generation = count.get();
            count.set(8);
            generation
        },
        || Some(vec![PathBuf::from("/tmp/new-file")]),
    )
    .unwrap();
    assert_eq!(files.paths, [PathBuf::from("/tmp/new-file")]);
    assert!(!files.cut);
}

#[test]
fn file_menu_accepts_file_urls_images_and_plain_text() {
    for kind in [
        "public.file-url",
        "public.png",
        "public.tiff",
        "public.jpeg",
    ] {
        assert!(supported(kind));
    }
    assert!(supported("public.utf8-plain-text"));
    assert!(supported("NSStringPboardType"));
    assert!(!supported("public.url"));
}

#[test]
fn clipboard_images_decode_png_tiff_and_jpeg_with_fallback_for_bad_data() {
    use image::{DynamicImage, ImageFormat};
    for (kind, format) in [
        ("public.png", ImageFormat::Png),
        ("public.tiff", ImageFormat::Tiff),
        ("public.jpeg", ImageFormat::Jpeg),
    ] {
        let mut data = std::io::Cursor::new(Vec::new());
        DynamicImage::new_rgb8(3, 2)
            .write_to(&mut data, format)
            .unwrap();
        let result = read_image(|ty| {
            if ty == kind {
                Some(data.get_ref().clone())
            } else if ty == "public.png" {
                Some(vec![0])
            } else {
                None
            }
        });
        let Ok(Some(Content::Image(image))) = result else {
            panic!("cannot decode {kind}")
        };
        assert_eq!((image.width(), image.height()), (3, 2));
    }
    assert!(read_image(|_| Some(vec![0])).is_err());
    assert!(matches!(read_image(|_| None), Ok(None)));
}
