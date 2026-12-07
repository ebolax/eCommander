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
