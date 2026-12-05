use super::*;
use rc_vfs::{ArchiveFormat, Attributes, EntryKind};

fn entry(name: &str, kind: EntryKind) -> Entry {
    Entry {
        name: name.into(),
        kind,
        size: 0,
        modified: None,
        created: None,
        accessed: None,
        attributes: Attributes::default(),
        hidden: false,
        owner: None,
    }
}

#[test]
fn local_folders_documents_and_bundles_keep_their_own_paths() {
    let dir = VfsPath::local("/Users/test");
    for item in [
        entry("Documents", EntryKind::Dir),
        entry("sample.txt", EntryKind::File),
        entry("Example.app", EntryKind::Dir),
    ] {
        assert_eq!(
            IconKey::of(&item, &dir),
            IconKey::File(dir.path.join(&item.name))
        );
    }
}

#[test]
fn remote_and_archive_paths_never_become_local_icon_requests() {
    let remote = VfsPath {
        backend: BackendId::Sftp { connection_id: 1 },
        path: "/Users/test".into(),
    };
    let archive = VfsPath::archive(VfsPath::local("/tmp/test.zip"), ArchiveFormat::Zip, "/");
    for dir in [remote, archive] {
        assert_eq!(
            IconKey::of(&entry("Example.APP", EntryKind::Dir), &dir),
            IconKey::Folder
        );
        assert_eq!(
            IconKey::of(&entry("sample.PDF", EntryKind::File), &dir),
            IconKey::Ext("pdf".into())
        );
    }
}
