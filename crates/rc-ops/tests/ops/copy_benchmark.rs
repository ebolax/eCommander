//! Opt-in measurement of actual queue transfers, never part of routine test runs.
use async_trait::async_trait;
use rc_ops::{Backend, JobKind, JobOptions, JobSpec, JobState, Queue, QueueConfig};
use rc_vfs::{BackendId, CopyWatch, LocalFs, Vfs, VfsError, VfsPath};
use std::{fs, io::Write, path::Path, sync::Arc, time::Instant};

struct StreamOnly;
#[async_trait]
impl rc_vfs::testing::Forward for StreamOnly {
    fn inner(&self) -> &dyn Vfs {
        &LocalFs
    }
    async fn copy_file(
        &self,
        from: &Path,
        _to: &Path,
        _watch: Arc<CopyWatch>,
    ) -> rc_vfs::Result<u64> {
        Err(VfsError::Unsupported {
            operation: "benchmark streaming fallback",
            path: from.to_path_buf(),
        })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "writes 128 MiB and 400 small files; run explicitly for local performance measurements"]
async fn local_copy_comparison() {
    let root = tempfile::tempdir().expect("temporary benchmark directory");
    let large = root.path().join("large.bin");
    let mut file = fs::File::create(&large).expect("create source");
    let bytes: Vec<u8> = (0..1024 * 1024).map(|i| (i % 251) as u8).collect();
    for _ in 0..128 {
        file.write_all(&bytes).expect("write source");
    }
    drop(file);
    let small = root.path().join("small");
    fs::create_dir(&small).expect("small source directory");
    for i in 0..400 {
        fs::write(small.join(format!("{i}.txt")), &bytes[..4096]).expect("small source");
    }
    println!(
        "Same filesystem, warm caches; medians of three runs. Clone results do not represent cross-disk throughput."
    );
    for (label, source) in [("128 MiB file", large), ("400 x 4 KiB files", small)] {
        for native in [false, true] {
            let backend: Arc<dyn Vfs> = if native {
                Arc::new(LocalFs)
            } else {
                Arc::new(StreamOnly)
            };
            let queue = Queue::new(QueueConfig::default(), Arc::new(|_| {}));
            queue.register(BackendId::Local, Backend::new(backend));
            let mut times = Vec::new();
            for round in 0..3 {
                let destination = root.path().join(format!("out-{label}-{native}-{round}"));
                let started = Instant::now();
                let job = queue
                    .submit(JobSpec {
                        kind: JobKind::Copy {
                            sources: vec![VfsPath::local(&source)],
                            target: VfsPath::local(&destination),
                        },
                        options: JobOptions::default(),
                    })
                    .expect("submit");
                let done = queue.wait(job.id).await.expect("complete");
                assert_eq!(done.state, JobState::Completed, "{:?}", done.failures);
                assert!(done.failures.is_empty());
                times.push(started.elapsed().as_secs_f64());
                fs::remove_dir_all(destination).expect("remove copied output");
            }
            times.sort_by(f64::total_cmp);
            println!(
                "{label}, {}: {:.6} s",
                if native { "automatic" } else { "stream only" },
                times[1]
            );
        }
    }
}
