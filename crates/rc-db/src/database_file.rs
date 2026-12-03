//! Recognising eCommander's own database file (RC-080-09).
//!
//! The engine's read guard must never hand eCommander's database to an operation that would
//! rewrite it as a plain file, so it asks what a file is before it touches it. This is the whole
//! of that question: SQLite's header and the name of the vault's table, which only eCommander's
//! database has. It says nothing about backups or restores; those came and went with the feature
//! that used them (the owner's decision of 2026-12-03).

use std::fs;
use std::io::Read as _;
use std::path::Path;

/// The first bytes of every SQLite file.
const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";

/// The table no other program creates: its name in the file says whose database it is.
const VAULT_TABLE: &[u8] = b"vault_meta";

/// Whether `path` holds eCommander's database, without SQLite: a regular file with SQLite's
/// header that names the vault table anywhere - where SQLite keeps its schema.
///
/// For a guard that cannot wait (the engine's read guard, RC-080-09). It fails closed: a SQLite
/// file that cannot be read to its end counts as one, because refusing an operation is cheap and
/// rewriting someone's database is not. Only a regular file is opened, so a pipe cannot block the
/// caller; the read goes in pieces, so a large file costs no more than a page at a time.
#[must_use]
pub fn looks_like_rcommander_database(path: &Path) -> bool {
    // Never open what is no regular file: a pipe would block the guard.
    if !fs::metadata(path).is_ok_and(|meta| meta.is_file()) {
        return false;
    }
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut header = [0_u8; 16];
    if file.read_exact(&mut header).is_err() || &header != SQLITE_HEADER {
        return false;
    }
    let mut buffer = vec![0_u8; 64 * 1024];
    // The end of the last piece, so a name across two pieces is found.
    let keep = VAULT_TABLE.len() - 1;
    let mut filled = 0;
    loop {
        let read = match file.read(&mut buffer[filled..]) {
            Ok(0) => return false,
            Ok(read) => read,
            Err(_) => return true,
        };
        let end = filled + read;
        if buffer[..end]
            .windows(VAULT_TABLE.len())
            .any(|window| window == VAULT_TABLE)
        {
            return true;
        }
        let tail = end.saturating_sub(keep);
        buffer.copy_within(tail..end, 0);
        filled = end - tail;
    }
}

#[cfg(test)]
#[path = "database_file_tests.rs"]
mod tests;
