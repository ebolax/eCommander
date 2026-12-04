//! Which key file `secrets.import_key` reads (RC-050-06): a file on this computer, by the text of
//! its path, before anything is opened.
//!
//! A key path may come from a file the person did not write - an `IdentityFile` of an imported
//! ssh_config - and opening a path that names another machine sends the person's credentials
//! there. On macOS every file of this computer, a mounted volume included, has an absolute `/...`
//! path, so only that form is read: a `//server/share/...` URL, a `\` device or verbatim path
//! (`\\?\`, `\\.\`, `\??\`), a Windows drive (`C:\...`), a URL, a relative path and a control
//! character are all refused.
//!
//! Windows let a WSL distribution's share (`\\wsl.localhost\...`) and a mapped drive through,
//! which were its own paths; the guard is stricter here on purpose, and a share the person wants
//! is mounted under `/Volumes` first.

/// Whether `path` names a key file on this computer.
#[must_use]
pub fn local_key_path(path: &str) -> bool {
    if path.chars().any(char::is_control) {
        return false;
    }
    let separator = |c: char| c == '\\' || c == '/';
    let mut chars = path.chars();
    match (chars.next(), chars.next()) {
        // Two separators: a share, a device or an NT path. None of them is this machine's file.
        (Some(first), Some(second)) if separator(first) && separator(second) => false,
        // `\...` and `\??\...`: the Windows forms, the second handed to the NT object manager.
        (Some(first), _) if separator(first) => false,
        // `C:\...`: a drive of a system this build does not run on.
        (Some(_), Some(':')) => false,
        // An absolute Unix path, which is every local file including a mounted volume's.
        (Some('/'), _) => true,
        _ => false,
    }
}
