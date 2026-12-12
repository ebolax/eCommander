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

use crate::{
    ArchiveRelease, Backend, ErrorPolicy, JobKind, JobOptions, JobSpec, Queue, QueueConfig,
    UpdateSettings,
};
use rc_vfs::{BackendId, LocalFs, Vfs, VfsPath};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};
use zip::{ZipWriter, write::SimpleFileOptions};

fn setup(path: &Path) -> Queue {
    let mut zip = ZipWriter::new(fs::File::create(path).unwrap());
    for name in ["a", "b", "c"] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(name.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
    queue.register(BackendId::Local, Backend::new(Arc::new(LocalFs)));
    queue
}

fn change(path: &Path, add: Vec<VfsPath>, remove: Vec<u64>, settings: UpdateSettings) -> JobSpec {
    JobSpec {
        kind: JobKind::ArchiveUpdate {
            archive: VfsPath::local(path),
            add,
            remove,
            under: String::new(),
            settings,
        },
        options: JobOptions {
            on_error: ErrorPolicy::Cancel,
            ..Default::default()
        },
    }
}

#[tokio::test]
async fn two_queued_deletions_cannot_reuse_shifted_indices() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.zip");
    let q = setup(&path);
    let list = q.create_list("Later").unwrap();
    let settings = UpdateSettings {
        deletion_revision: LocalFs.local_stamp(&path).await.unwrap(),
        ..Default::default()
    };
    let submit = |index| {
        q.submit_into(change(&path, vec![], vec![index], settings), None, list.id)
            .unwrap()
            .id
    };
    let first = submit(0);
    let second = submit(1);
    q.start_list(list.id).unwrap();
    let done = q.wait(first).await.unwrap();
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    assert_eq!(
        q.wait(second).await.unwrap().failures[0].code,
        "archive_changed"
    );
    let zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    assert_eq!(
        zip.file_names().map(Result::unwrap).collect::<Vec<_>>(),
        ["b", "c"]
    );
}

struct ChangeSource(PathBuf, bool);
impl ArchiveRelease for ChangeSource {
    fn release(&self, _: &VfsPath) {
        let modified = self.0.metadata().unwrap().modified().unwrap();
        if self.1 {
            let other = self.0.with_extension("new");
            fs::write(&other, b"new").unwrap();
            fs::rename(other, &self.0).unwrap();
        } else {
            fs::write(&self.0, b"new").unwrap();
        }
        fs::File::open(&self.0)
            .unwrap()
            .set_modified(modified)
            .unwrap();
    }
}

#[tokio::test]
async fn move_keeps_replaced_or_edited_sources_of_same_size_and_mtime() {
    for replace in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.zip");
        let q = setup(&path);
        let source = dir.path().join("item");
        fs::write(&source, b"old").unwrap();
        q.set_archive_release(Arc::new(ChangeSource(source.clone(), replace)));
        let job = q
            .submit(change(
                &path,
                vec![VfsPath::local(&source)],
                vec![],
                UpdateSettings {
                    delete_sources: true,
                    ..Default::default()
                },
            ))
            .unwrap();
        let done = q.wait(job.id).await.unwrap();
        assert_eq!(done.failures[0].code, "source_changed");
        assert_eq!(fs::read(&source).unwrap(), b"new");
        let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
        assert_eq!(
            io::read_to_string(zip.by_name("item").unwrap()).unwrap(),
            "old"
        );
    }
}

#[tokio::test]
async fn update_preserves_private_mode_acl_and_extended_attributes() {
    use std::{os::unix::fs::PermissionsExt, process::Command};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.zip");
    let q = setup(&path);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let run = |program: &str, args: &[&str]| {
        let output = Command::new(program)
            .args(args)
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    run("/usr/bin/xattr", &["-w", "com.ecommander.test", "preserve"]);
    let tags = "com.apple.metadata:_kMDItemUserTags";
    // A binary property list containing a single Finder tag.
    run(
        "/usr/bin/xattr",
        &[
            "-wx",
            tags,
            "62706c6973743030a101585265766965770a36080a0000000000000101000000000000000200000000000000000000000000000013",
        ],
    );
    let quarantine = "com.apple.quarantine";
    run(
        "/usr/bin/xattr",
        &["-w", quarantine, "0081;67676767;eCommander;"],
    );
    let read_attr = |name| run("/usr/bin/xattr", &["-px", name]);
    let before = [read_attr(tags), read_attr(quarantine)];
    run("/bin/chmod", &["+a", "everyone deny execute"]);
    let revision = LocalFs.local_stamp(&path).await.unwrap();
    let job = q
        .submit(change(
            &path,
            vec![],
            vec![0],
            UpdateSettings {
                deletion_revision: revision,
                ..Default::default()
            },
        ))
        .unwrap();
    let done = q.wait(job.id).await.unwrap();
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(
        run("/usr/bin/xattr", &["-p", "com.ecommander.test"]).trim(),
        "preserve"
    );
    assert_eq!([read_attr(tags), read_attr(quarantine)], before);
    assert!(run("/bin/ls", &["-le"]).contains("deny execute"));
}
