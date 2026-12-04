//! Foreign path shapes the program may be handed: a Windows drive letter in a stored name, and a
//! path that reaches another machine.
//!
//! macOS is the only supported target (docs/PROJECT_STATE.md), so there are no long-path
//! (`\\?\`) rewrites and no distribution shares to split. What is left is text judgement: names read
//! an archive, a listing or a terminal may still be Windows-shaped, and a path that names a
//! network share is refused before anything opens it.

/// What a path reaches on another machine, from [`network_path`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkPath {
    /// A share, as `\\server\share` or `//server/share`.
    Share(String),
    /// A device or NT path (`\\.\pipe\x`, `\\?\GLOBALROOT\...`, `\??\UNC\...`) or a UNC path
    /// without a share: the system may still send it to a server.
    Other,
}

/// What `text` reaches on another machine when the system opens it, or `None` for a path that
/// stays on this one: a drive path, a relative or root-relative path, or a plain Unix path.
///
/// Opening a share makes the system sign in to its server with the person's credentials; a path a
/// terminal's output or an agent names is judged here before anything opens it (RC-080-10). The
/// `\\?\` and `\\.\` forms are Windows spellings, kept because they arrive in foreign text - an
/// archive's stored names, a Total Commander ini, a listing pasted from another machine.
/// Judged on the text alone, `/` read as `\`, so the rule is the same for every source.
#[must_use]
pub fn network_path(text: &str) -> Option<NetworkPath> {
    let text = text.replace('/', "\\");
    let rest = text.trim_start_matches('\\');
    let lead = text.len() - rest.len();
    if lead == 1 && (rest == "??" || rest.starts_with(r"??\")) {
        return Some(NetworkPath::Other);
    }
    if lead < 2 {
        return None;
    }
    let unc = match rest.strip_prefix(r"?\").or_else(|| rest.strip_prefix(r".\")) {
        Some(device) if drive_root(device) => return None,
        Some(device) => match device.get(..4) {
            Some(prefix) if prefix.eq_ignore_ascii_case(r"UNC\") => &device[4..],
            _ => return Some(NetworkPath::Other),
        },
        None => rest,
    };
    let mut parts = unc.split('\\');
    match (parts.next(), parts.next()) {
        (Some(server), Some(share)) if !server.is_empty() && !share.is_empty() => {
            Some(NetworkPath::Share(format!(r"\\{server}\{share}")))
        }
        _ => Some(NetworkPath::Other),
    }
}

/// Whether `text` starts with a drive and its root: `C:` or `C:\...`.
fn drive_root(text: &str) -> bool {
    drive_letter(text).is_some() && text.as_bytes().get(2).is_none_or(|&byte| byte == b'\\')
}

/// The drive letter `text` starts with, as written: of `C:`, `c:\x`, `D:/`, also `C:x`; `None`
/// for `c`, `/C:` and anything else. What follows the colon - a separator, nothing, a name - is
/// the caller's to judge; the two characters before it are ASCII, so `text[2..]` is sound.
///
/// macOS has no drive letters; this reads names that came from elsewhere.
#[must_use]
pub fn drive_letter(text: &str) -> Option<char> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(letter), Some(':')) if letter.is_ascii_alphabetic() => Some(letter),
        _ => None,
    }
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
