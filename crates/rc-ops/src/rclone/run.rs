//! One rclone process per selected entry, followed by filtered, flat metadata cleanup.

use super::{Spec, Status};
use crate::{
    JobState,
    runner::{Runner, Stop},
};
use serde::Deserialize;
use std::{
    collections::HashSet,
    ffi::OsString,
    path::{Component, Path},
};

#[derive(Deserialize)]
struct Listed {
    #[serde(rename = "Path")]
    path: String,
    #[serde(rename = "IsDir")]
    is_dir: bool,
}

fn args(operation: &str, paths: &[&Path], excludes: &str) -> Vec<OsString> {
    let mut args = vec![operation.into()];
    args.extend(paths.iter().map(|path| path.as_os_str().to_owned()));
    for pattern in excludes.lines().filter(|line| !line.is_empty()) {
        args.extend([OsString::from("--exclude"), pattern.into()]);
    }
    args.extend(
        [
            "--use-json-log",
            "--log-level=INFO",
            "--stats=1s",
            "--stats-unit=bytes",
        ]
        .map(OsString::from),
    );
    args
}

impl Runner {
    pub(crate) async fn rclone_sync(&mut self, spec: &Spec) -> Result<(), Stop> {
        if self.read_guard.is_some() {
            return Err(self.rclone_failure(
                &spec.root.path,
                "external sync is unavailable to guarded callers",
            ));
        }
        spec.check_local()
            .map_err(|error| self.rclone_failure(&spec.target.path, error.to_string()))?;
        // Revalidate immediately before use too, including jobs that waited in the queue.
        let checked = super::prepare(
            spec.root.clone(),
            spec.sources.clone(),
            spec.target.clone(),
            spec.command.to_str().unwrap_or_default(),
            &spec.excludes,
        )
        .await
        .map_err(|error| self.rclone_failure(&spec.target.path, error.to_string()))?;
        if checked.root != spec.root || checked.target != spec.target {
            return Err(self.rclone_failure(
                &spec.target.path,
                "source or target folder changed while queued",
            ));
        }
        self.progress.rclone = Some(Status {
            phase: "scanning".into(),
            count: spec.sources.len() as u64,
            ..Default::default()
        });
        self.job
            .update(|snapshot| snapshot.state = JobState::Running);
        self.tick(true);
        // Let rclone match top-level selections as well; copyto's single-file mode otherwise
        // bypasses filters. This lists only the current folder, never a recursive pre-scan.
        let mut list = args("lsjson", &[&spec.root.path], &spec.excludes);
        list.extend(["--max-depth=1", "--no-modtime", "--no-mimetype"].map(OsString::from));
        let output = self
            .rclone_process(&spec.command, &list, &spec.root.path, true, true)
            .await?;
        let listed: Vec<Listed> = serde_json::from_slice(&output)
            .map_err(|error| self.rclone_failure(&spec.root.path, error.to_string()))?;
        let admitted: HashSet<_> = listed.into_iter().map(|entry| entry.path).collect();
        let selected: Vec<_> = spec
            .sources
            .iter()
            .filter(|source| {
                source
                    .path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| admitted.contains(name))
            })
            .collect();
        self.progress.files_total = selected.len() as u64;
        if let Some(status) = &mut self.progress.rclone {
            status.count = selected.len() as u64;
        }
        let mut folders = Vec::new();
        for (index, source) in selected.iter().enumerate() {
            self.checkpoint().await?;
            let name = source.path.file_name().expect("validated source");
            let dest = spec.target.path.join(name);
            // Never follow a selected symlink or a top-level destination symlink outside the
            // folders approved by the caller. rclone also ignores nested symlinks by default.
            let metadata = tokio::fs::symlink_metadata(&source.path)
                .await
                .map_err(|error| self.rclone_failure(&source.path, error.to_string()))?;
            if metadata.is_symlink() || (!metadata.is_dir() && !metadata.is_file()) {
                return Err(self.rclone_failure(
                    &source.path,
                    "selected entry is not a regular file or folder",
                ));
            }
            if let Some(status) = &mut self.progress.rclone {
                *status = Status {
                    phase: "scanning".into(),
                    index: index as u64 + 1,
                    count: status.count,
                    entry_name: name.to_string_lossy().into_owned(),
                    ..Default::default()
                };
            }
            self.progress.current = Some((*source).clone());
            let _lease = self
                .claim_target(&rc_vfs::VfsPath::local(&dest), metadata.is_dir())
                .await?;
            if tokio::fs::symlink_metadata(&dest)
                .await
                .is_ok_and(|meta| meta.is_symlink())
            {
                return Err(self.rclone_failure(&dest, "destination is a symbolic link"));
            }
            self.tick(true);
            let mut command = args(
                if metadata.is_dir() { "sync" } else { "copyto" },
                &[&source.path, &dest],
                if metadata.is_dir() {
                    &spec.excludes
                } else {
                    ""
                },
            );
            command.extend(["--modify-window", "2s"].map(OsString::from));
            if metadata.is_dir() {
                command.push("--create-empty-src-dirs".into());
            }
            self.rclone_process(&spec.command, &command, &source.path, false, true)
                .await?;
            if metadata.is_dir() {
                folders.push((dest, self.progress.rclone.clone()));
            }
            self.progress.files_done = index as u64 + 1;
            self.tick(true);
        }
        if spec.clean_metadata && Path::new("/usr/sbin/dot_clean").is_file() {
            for (folder, status) in folders {
                let _lease = self
                    .claim_target(&rc_vfs::VfsPath::local(&folder), true)
                    .await?;
                self.progress.rclone = status;
                if let Some(status) = &mut self.progress.rclone {
                    status.phase = "finishing".into();
                }
                self.progress.current = Some(rc_vfs::VfsPath::local(&folder));
                self.tick(true);
                // A recursive dot_clean would touch excluded destination directories. Enumerate
                // only admitted directories and clean each flat, without following symlinks.
                let mut list = args("lsjson", &[&folder], &spec.excludes);
                list.extend(
                    [
                        "--recursive",
                        "--dirs-only",
                        "--no-modtime",
                        "--no-mimetype",
                    ]
                    .map(OsString::from),
                );
                let output = self
                    .rclone_process(&spec.command, &list, &folder, true, true)
                    .await?;
                let listed: Vec<Listed> = serde_json::from_slice(&output)
                    .map_err(|error| self.rclone_failure(&folder, error.to_string()))?;
                let mut dirs = vec![folder.clone()];
                for entry in listed {
                    let path = Path::new(&entry.path);
                    if entry.is_dir
                        && !path.as_os_str().is_empty()
                        && path
                            .components()
                            .all(|part| matches!(part, Component::Normal(_)))
                    {
                        dirs.push(folder.join(path));
                    }
                }
                for dir in dirs {
                    self.rclone_process(
                        Path::new("/usr/sbin/dot_clean"),
                        &["-f".into(), dir.into_os_string()],
                        &folder,
                        false,
                        false,
                    )
                    .await?;
                }
            }
        }
        self.checkpoint().await?;
        self.tick(true);
        Ok(())
    }
}
