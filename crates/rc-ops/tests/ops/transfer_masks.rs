//! Recursive transfer masks must not turn a partial move into a whole-directory rename.
use crate::support::Harness;
use async_trait::async_trait;
use rc_ops::{Backend, JobKind, JobOptions, JobSpec, JobState};
use rc_vfs::{BackendId, Entry, LocalFs, Vfs, VfsPath};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

struct NoExcludedListings;
#[async_trait]
impl rc_vfs::testing::Forward for NoExcludedListings {
    fn inner(&self) -> &dyn Vfs {
        &LocalFs
    }
    async fn list(&self, dir: &Path) -> rc_vfs::Result<Vec<Entry>> {
        let name = dir.file_name().unwrap().to_str().unwrap();
        assert!(
            !matches!(name, "node_modules" | "vendor" | ".git"),
            "excluded directory was listed: {dir:?}"
        );
        LocalFs.list(dir).await
    }
}

fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("project");
    for name in ["src/deep", "empty", "node_modules", "src/vendor", ".git"] {
        fs::create_dir_all(source.join(name)).unwrap();
    }
    for name in [
        "top.json",
        "notes.txt",
        "README",
        "src/deep/config.JSON",
        "src/deep/keep.txt",
        "node_modules/dependency.json",
        "src/vendor/package.json",
        ".git/config.json",
    ] {
        fs::write(source.join(name), name.as_bytes()).unwrap();
    }
    let target = root.path().join("out");
    (root, source, target)
}

async fn transfer(source: &Path, target: &Path, mask: &str, moving: bool) -> rc_ops::JobSnapshot {
    let harness = Harness::start();
    harness
        .queue
        .register(BackendId::Local, Backend::new(Arc::new(NoExcludedListings)));
    let sources = vec![VfsPath::local(source)];
    let target = VfsPath::local(target);
    let done = harness
        .run(JobSpec {
            kind: if moving {
                JobKind::Move { sources, target }
            } else {
                JobKind::Copy { sources, target }
            },
            options: JobOptions {
                file_mask: Some(mask.into()),
                ..Default::default()
            },
        })
        .await;
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(done.failures.is_empty(), "{done:?}");
    done
}

#[tokio::test]
async fn recursive_copy_excludes_directories_before_listing_and_keeps_dotless_files() {
    let (_root, source, target) = fixture();
    let done = transfer(
        &source,
        &target,
        r"*.* | node_modules\ vendor\ .git\",
        false,
    )
    .await;
    assert_eq!(done.progress.files_total, 5);
    let out = target.join("project");
    for name in [
        "top.json",
        "notes.txt",
        "README",
        "src/deep/config.JSON",
        "src/deep/keep.txt",
    ] {
        assert_eq!(
            fs::read(out.join(name)).unwrap(),
            fs::read(source.join(name)).unwrap()
        );
    }
    assert!(out.join("empty").is_dir());
    for name in ["node_modules", "src/vendor", ".git"] {
        assert!(!out.join(name).exists());
    }
}

#[tokio::test]
async fn masked_move_leaves_unmatched_files_and_excluded_trees_at_the_source() {
    let (_root, source, target) = fixture();
    let done = transfer(
        &source,
        &target,
        r"*.json | node_modules\ vendor\ .git\",
        true,
    )
    .await;
    assert_eq!(done.progress.files_total, 2);
    for name in ["top.json", "src/deep/config.JSON"] {
        assert!(target.join("project").join(name).is_file());
        assert!(!source.join(name).exists());
    }
    for name in [
        "notes.txt",
        "README",
        "src/deep/keep.txt",
        "node_modules/dependency.json",
        "src/vendor/package.json",
        ".git/config.json",
    ] {
        assert!(source.join(name).is_file(), "source lost {name}");
        assert!(!target.join("project").join(name).exists());
    }
}

#[tokio::test]
async fn exclusion_only_and_bare_folder_exclusions_apply_to_nested_folders() {
    let (_root, source, target) = fixture();
    let done = transfer(&source, &target, "| node_modules vendor .git", false).await;
    assert_eq!(done.progress.files_total, 5);
    assert!(target.join("project/src/deep/config.JSON").is_file());
    assert!(!target.join("project/node_modules").exists());
    assert!(!target.join("project/src/vendor").exists());
}

#[tokio::test]
async fn a_top_level_excluded_directory_is_neither_listed_nor_moved() {
    let (_root, source, target) = fixture();
    let excluded = source.join("node_modules");
    let done = transfer(&excluded, &target, r"*.* | node_modules\", true).await;
    assert_eq!(done.progress.files_total, 0);
    assert!(excluded.join("dependency.json").exists());
    assert!(!target.join("node_modules").exists());
}

#[tokio::test]
async fn partial_move_through_a_directory_link_keeps_the_link_and_its_original_contents() {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir().unwrap();
    let real = root.path().join("real");
    fs::create_dir(&real).unwrap();
    fs::write(real.join("keep.txt"), b"keep").unwrap();
    fs::write(real.join("copy.json"), b"copy").unwrap();
    let link = root.path().join("linked");
    symlink(&real, &link).unwrap();
    let target = root.path().join("out");
    transfer(&link, &target, "*.json", true).await;
    assert!(link.is_symlink());
    assert!(real.join("keep.txt").is_file());
    assert!(real.join("copy.json").is_file());
    assert_eq!(fs::read(target.join("linked/copy.json")).unwrap(), b"copy");
    assert!(!target.join("linked/keep.txt").exists());
}

#[test]
fn queue_batches_and_serialization_preserve_masks_and_accept_older_job_options() {
    let old: JobOptions = serde_json::from_str("{}").unwrap();
    assert!(old.file_mask.is_none());
    let spec = JobSpec {
        kind: JobKind::Move {
            sources: vec![VfsPath::local("/src/a"), VfsPath::local("/src/b")],
            target: VfsPath::local("/out"),
        },
        options: JobOptions {
            file_mask: Some(r"*.json | node_modules\".into()),
            ..Default::default()
        },
    };
    let json = serde_json::to_string(&spec).unwrap();
    let restored: JobSpec = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, spec);
    let jobs = rc_ops::per_item(restored);
    assert_eq!(jobs.len(), 2);
    assert!(
        jobs.iter()
            .all(|job| job.options.file_mask == spec.options.file_mask)
    );
}

#[tokio::test]
async fn masked_moves_between_vfs_backends_preserve_unmatched_source_entries() {
    use crate::support::{exists, mem, read, write};
    let harness = Harness::start();
    let source = harness.memory(1);
    let target = harness.memory(2);
    write(&source, "/project/sub/keep.json", b"json").await;
    write(&source, "/project/sub/stay.txt", b"text").await;
    write(&source, "/project/node_modules/skip.json", b"skip").await;
    let done = harness
        .run(JobSpec {
            kind: JobKind::Move {
                sources: vec![mem(1, "/project")],
                target: mem(2, "/out"),
            },
            options: JobOptions {
                file_mask: Some(r"*.json | node_modules\".into()),
                ..Default::default()
            },
        })
        .await;
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    assert!(done.failures.is_empty());
    assert_eq!(read(&target, "/out/project/sub/keep.json").await, b"json");
    assert!(!exists(&source, "/project/sub/keep.json").await);
    assert!(exists(&source, "/project/sub/stay.txt").await);
    assert!(exists(&source, "/project/node_modules/skip.json").await);
    assert!(!exists(&target, "/out/project/node_modules").await);
}

#[tokio::test]
async fn case_only_move_as_does_not_bypass_the_source_file_mask() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("notes.txt");
    fs::write(&source, b"unchanged").unwrap();
    let harness = Harness::start();
    harness.local();
    let done = harness
        .run(JobSpec {
            kind: JobKind::MoveAs {
                source: VfsPath::local(&source),
                target: VfsPath::local(root.path().join("NOTES.TXT")),
            },
            options: JobOptions {
                file_mask: Some("*.json".into()),
                ..Default::default()
            },
        })
        .await;
    assert_eq!(done.state, JobState::Completed, "{done:?}");
    let names: Vec<_> = fs::read_dir(root.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("notes.txt")]);
}
