use std::io;

use super::in_use;

/// An open file never blocks a rename here (RC-110-26): that was Windows' sharing violation. On
/// macOS access denied means a folder that may not be written to, reported at once instead of
/// after five tries.
#[test]
fn nothing_counts_as_a_file_open_elsewhere() {
    assert!(!in_use(&io::Error::from(io::ErrorKind::PermissionDenied)));
    assert!(!in_use(&io::Error::from_raw_os_error(32)));
    assert!(!in_use(&io::Error::from(io::ErrorKind::NotFound)));
}
