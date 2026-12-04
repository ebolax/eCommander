use std::path::Path;

use super::{panel_to_shell_path, shell_to_panel_path};

#[test]
fn an_absolute_path_reports_the_panel_folder_of_itself() {
    assert_eq!(
        shell_to_panel_path("/Users/me/src"),
        Some(std::path::PathBuf::from("/Users/me/src"))
    );
    assert_eq!(shell_to_panel_path("/"), Some(std::path::PathBuf::from("/")));
}

#[test]
fn a_relative_or_empty_name_has_no_panel_folder() {
    for reported in ["", "src", "./src", "Volumes/Mac", r"\Users\me"] {
        assert_eq!(shell_to_panel_path(reported), None, "{reported:?}");
    }
}

#[test]
fn a_panel_folder_is_given_to_the_shell_as_it_stands() {
    assert_eq!(
        panel_to_shell_path(Path::new("/Users/me/src")).as_deref(),
        Some("/Users/me/src")
    );
    assert_eq!(
        panel_to_shell_path(Path::new("/tmp/a b/c")).as_deref(),
        Some("/tmp/a b/c")
    );
}

#[test]
fn a_path_the_shell_cannot_be_given_is_refused() {
    use std::os::unix::ffi::OsStringExt as _;

    // Not UTF-8: a name a foreign backend handed over byte by byte.
    let path = std::path::PathBuf::from(std::ffi::OsString::from_vec(vec![0xff, 0xfe]));
    assert_eq!(panel_to_shell_path(&path), None);
}
