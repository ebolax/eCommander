use super::*;

fn request(names: &[&str]) -> ShellRequest {
    ShellRequest {
        folder: PathBuf::from("/tmp/files"),
        names: names.iter().map(|s| (*s).to_owned()).collect(),
        own: Vec::new(),
        anchor: Anchor::Pointer,
    }
}

#[test]
fn local_selections_keep_all_names_and_the_background_targets_the_folder() {
    assert_eq!(
        request(&[]).paths(),
        Some(vec![PathBuf::from("/tmp/files")])
    );
    assert_eq!(
        request(&["a.txt", "\u{d6}rnek klas\u{f6}r", "a\"b"]).paths(),
        Some(vec![
            PathBuf::from("/tmp/files/a.txt"),
            PathBuf::from("/tmp/files/\u{d6}rnek klas\u{f6}r"),
            PathBuf::from("/tmp/files/a\"b")
        ])
    );
}

#[test]
fn native_paths_cannot_escape_the_selected_folder() {
    for name in ["", ".", "..", "../other", "/tmp/other", "a/b", "nul\0name"] {
        assert!(request(&[name]).paths().is_none(), "{name:?}");
    }
    let mut relative = request(&["file"]);
    relative.folder = PathBuf::from("relative");
    assert!(relative.paths().is_none());
    let mut oversized = request(&["file"]);
    oversized.names = vec!["file".to_owned(); MAX_NAMES + 1];
    assert!(oversized.paths().is_none());
}

#[test]
fn services_accept_file_and_path_input_without_claiming_unrelated_formats() {
    for kind in crate::platform::clipboard_files::SERVICE_TYPES {
        assert!(crate::platform::clipboard_files::file_service_type(kind));
    }
    assert!(!crate::platform::clipboard_files::file_service_type(
        "public.png"
    ));
}
