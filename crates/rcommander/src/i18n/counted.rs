//! The texts that name more than one number (RC-110-91). A pair `<key>.one`/`<key>.other` takes
//! its form from one number, its `{count}` (RC-110-82); a text with several numbers a word agrees
//! with is a frame `<frame>` whose placeholders are parts, each a pair `<frame>.<part>` of its own
//! chosen by its own number, so "1 file, 2 folders" reads right. The frame puts the parts in the
//! order English reads them. The repo lint `counted_texts` keeps a number from going into a text
//! any other way.

use crate::{format, i18n::t};

/// The texts with several numbers, from the English catalogue (RC-100-47 dropped the others).
pub struct Counted;

impl Counted {
    /// `n` grouped as English writes it: `1,234,567`.
    fn n(n: u64) -> String {
        format::count(n)
    }

    /// The panel's status line: of the sizes, files and folders shown, how much is selected -
    /// each pair `(selected, all)`.
    pub fn panel_status(
        (selected_size, size): (String, String),
        (selected_files, files): (u64, u64),
        (selected_dirs, dirs): (u64, u64),
    ) -> String {
        let files = t!(
            "panel.status.files",
            count = Self::n(files),
            selected = Self::n(selected_files),
        );
        let dirs = t!(
            "panel.status.dirs",
            count = Self::n(dirs),
            selected = Self::n(selected_dirs),
        );
        t!(
            "panel.status",
            selected_size = selected_size,
            size = size,
            files = files,
            dirs = dirs,
        )
    }

    /// "3 files, 1 folder" of the properties dialog.
    pub fn files_and_folders(files: u64, dirs: u64) -> String {
        let files = t!("props.files_and_folders.files", count = Self::n(files));
        let dirs = t!("props.files_and_folders.dirs", count = Self::n(dirs));
        t!("props.files_and_folders", files = files, dirs = dirs)
    }

    /// What the disk usage window has counted so far.
    pub fn disk_usage_total(size: String, files: u64, folders: u64) -> String {
        let files = t!("disk_usage.total.files", count = Self::n(files));
        let folders = t!("disk_usage.total.folders", count = Self::n(folders));
        t!(
            "disk_usage.total",
            size = size,
            files = files,
            folders = folders
        )
    }

    /// What the quick view shows of a folder.
    pub fn quick_dir(files: u64, dirs: u64, size: String) -> String {
        let files = t!("viewer.quick_dir.files", count = Self::n(files));
        let dirs = t!("viewer.quick_dir.dirs", count = Self::n(dirs));
        t!("viewer.quick_dir", files = files, dirs = dirs, size = size)
    }

    /// The question before a folder of the connection manager is deleted with what it holds.
    pub fn delete_folder(name: &str, folders: u64, connections: u64) -> String {
        let folders = t!(
            "connections.delete_folder.folders",
            count = Self::n(folders)
        );
        let connections = t!(
            "connections.delete_folder.connections",
            count = Self::n(connections)
        );
        t!(
            "connections.delete_folder",
            name = name,
            folders = folders,
            connections = connections,
        )
    }

    /// A job's files and bytes done of all.
    pub fn progress_counts(
        (files_done, files): (u64, u64),
        (bytes_done, bytes): (String, String),
    ) -> String {
        let files = t!(
            "ops.progress_counts.files",
            count = Self::n(files),
            done = Self::n(files_done),
        );
        t!(
            "ops.progress_counts",
            files = files,
            bytes_done = bytes_done,
            bytes = bytes
        )
    }

    /// The title of a checksum file's check: its lines by what they found, `[ok, mismatch,
    /// missing, unreadable, invalid]`.
    pub fn checksum_verified(file: &str, lines: [u64; 5]) -> String {
        let [ok, mismatch, missing, unreadable, invalid] = lines;
        t!(
            "checksum.result.verified",
            file = file,
            ok = t!("checksum.result.verified.ok", count = Self::n(ok)),
            mismatch = t!(
                "checksum.result.verified.mismatch",
                count = Self::n(mismatch)
            ),
            missing = t!("checksum.result.verified.missing", count = Self::n(missing)),
            unreadable = t!(
                "checksum.result.verified.unreadable",
                count = Self::n(unreadable)
            ),
            invalid = t!("checksum.result.verified.invalid", count = Self::n(invalid)),
        )
    }

    /// The note a host key import leaves: `[added, unchanged, conflicts, skipped]`.
    pub fn host_keys_imported(path: &str, keys: [u64; 4]) -> String {
        let [added, unchanged, conflicts, skipped] = keys;
        t!(
            "settings.host_keys.imported",
            path = path,
            added = t!("settings.host_keys.imported.added", count = Self::n(added)),
            unchanged = t!(
                "settings.host_keys.imported.unchanged",
                count = Self::n(unchanged)
            ),
            conflicts = t!(
                "settings.host_keys.imported.conflicts",
                count = Self::n(conflicts)
            ),
            skipped = t!(
                "settings.host_keys.imported.skipped",
                count = Self::n(skipped)
            ),
        )
    }

    /// What a selection read from a file or the clipboard found.
    pub fn selection_loaded(selected: u64, missing: u64) -> String {
        let selected = t!("selection.loaded.selected", count = Self::n(selected));
        let missing = t!("selection.loaded.missing", count = Self::n(missing));
        t!("selection.loaded", selected = selected, missing = missing)
    }

    /// An archive test's result: `[passed, damaged, encrypted]` entries.
    pub fn archive_test(name: &str, state: &str, entries: [u64; 3]) -> String {
        let [passed, damaged, encrypted] = entries;
        t!(
            "archive.test.result",
            name = name,
            state = state,
            passed = t!("archive.test.result.passed", count = Self::n(passed)),
            damaged = t!("archive.test.result.damaged", count = Self::n(damaged)),
            encrypted = t!("archive.test.result.encrypted", count = Self::n(encrypted)),
        )
    }

    /// What a synchronisation's comparison found: `[equal, different, left_only, right_only]`.
    pub fn sync_found(files: [u64; 4]) -> String {
        let [equal, different, left_only, right_only] = files;
        t!(
            "sync.found",
            equal = t!("sync.found.equal", count = Self::n(equal)),
            different = t!("sync.found.different", count = Self::n(different)),
            left_only = t!("sync.found.left_only", count = Self::n(left_only)),
            right_only = t!("sync.found.right_only", count = Self::n(right_only)),
        )
    }

    /// A transfer list loaded with entries that could not be.
    pub fn loaded_unloadable(jobs: u64, unloadable: u64) -> String {
        let unloadable = t!(
            "queue.note.loaded_unloadable.unloadable",
            count = Self::n(unloadable)
        );
        t!(
            "queue.note.loaded_unloadable",
            count = Self::n(jobs),
            unloadable = unloadable
        )
    }

    /// Attributes set on some entries and not on others.
    pub fn attributes_partly(changed: u64, failed: u64) -> String {
        let failed = t!("props.attributes_partly.failed", count = Self::n(failed));
        t!(
            "props.attributes_partly",
            count = Self::n(changed),
            failed = failed
        )
    }

    /// How many of the multi-rename tool's entries get a new name.
    pub fn rename_changes(changes: u64, total: u64) -> String {
        let total = t!("multi_rename.changes.total", count = Self::n(total));
        t!(
            "multi_rename.changes",
            count = Self::n(changes),
            total = total
        )
    }

    /// The conflicts among the multi-rename tool's new names.
    pub fn rename_conflicts(conflicts: u64, changes: u64) -> String {
        let changes = t!("multi_rename.conflicts.changes", count = Self::n(changes));
        t!(
            "multi_rename.conflicts",
            count = Self::n(conflicts),
            changes = changes
        )
    }

    /// A running search: what it found among the entries it checked, and where it is.
    pub fn search_running(found: u64, entries: u64, dir: String) -> String {
        let entries = t!("search.running.entries", count = Self::n(entries));
        t!(
            "search.running",
            count = Self::n(found),
            entries = entries,
            dir = dir
        )
    }
}
