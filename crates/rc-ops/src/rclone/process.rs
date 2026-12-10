//! Bounded subprocess pipes and process-group pause/cancel. Every child is reaped.

use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use std::{ffi::OsString, path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command};

use crate::{
    Failure, OpsError,
    runner::{Runner, Stop},
};

const MAX_OUTPUT: usize = 16 * 1024 * 1024;

struct Group(Option<Pid>);
impl Group {
    fn signal(&self, signal: Signal) {
        if let Some(pid) = self.0 {
            let _ = killpg(pid, signal);
        }
    }
}
impl Drop for Group {
    fn drop(&mut self) {
        self.signal(Signal::SIGKILL);
    }
}

impl Runner {
    pub(super) fn rclone_failure(&self, path: &Path, reason: impl Into<String>) -> Stop {
        Stop::Failed(Failure::new(
            &rc_vfs::VfsPath::local(path),
            &OpsError::RcloneFailed {
                path: path.into(),
                reason: reason.into(),
            },
        ))
    }

    pub(super) async fn rclone_process(
        &mut self,
        program: &Path,
        args: &[OsString],
        path: &Path,
        capture: bool,
        strict: bool,
    ) -> Result<Vec<u8>, Stop> {
        self.checkpoint().await?;
        let mut command = Command::new(program);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        command.process_group(0);
        let mut child = command
            .spawn()
            .map_err(|error| self.rclone_failure(path, error.to_string()))?;
        let mut group = Group(child.id().map(|id| Pid::from_raw(id as i32)));
        let mut stdout = child.stdout.take().expect("piped stdout");
        let mut stderr = child.stderr.take().expect("piped stderr");
        let (mut out_buffer, mut err_buffer) = ([0; 8192], [0; 8192]);
        let (mut out_eof, mut err_eof) = (false, false);
        let (mut output, mut line) = (Vec::new(), Vec::new());
        let mut last_error = String::new();
        let mut status = None;
        let base = self.progress.bytes_done;
        let mut clock = tokio::time::interval(Duration::from_millis(50));
        loop {
            tokio::select! {
                read = stdout.read(&mut out_buffer), if !out_eof => {
                    let count = read.map_err(|error| self.rclone_failure(path, error.to_string()))?;
                    out_eof = count == 0;
                    if capture {
                        if output.len() + count > MAX_OUTPUT { return Err(self.rclone_failure(path, "directory listing is too large")); }
                        output.extend_from_slice(&out_buffer[..count]);
                    } else {
                        output.extend_from_slice(&out_buffer[..count]);
                        if output.len() > 8192 { output.drain(..output.len() - 8192); }
                    }
                }
                read = stderr.read(&mut err_buffer), if !err_eof => {
                    let count = read.map_err(|error| self.rclone_failure(path, error.to_string()))?;
                    err_eof = count == 0;
                    for byte in &err_buffer[..count] {
                        if *byte == b'\n' {
                            if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&line) {
                                if !capture { apply_stats(&mut self.progress, &value, base); }
                                if value.get("level").and_then(|v| v.as_str()).is_some_and(|level| matches!(level, "error" | "fatal")) {
                                    last_error = value.get("msg").and_then(|v| v.as_str()).unwrap_or_default().chars().take(2048).collect();
                                }
                            } else if !line.is_empty() {
                                last_error = String::from_utf8_lossy(&line).chars().take(2048).collect();
                            }
                            line.clear();
                        } else if line.len() < 65536 { line.push(*byte); }
                    }
                    self.tick(false);
                }
                _ = clock.tick() => {
                    let paused = self.job.control.is_paused();
                    if paused { group.signal(Signal::SIGSTOP); }
                    let checkpoint = self.checkpoint().await;
                    if paused { group.signal(Signal::SIGCONT); }
                    if let Err(stop) = checkpoint {
                        group.signal(Signal::SIGTERM);
                        if tokio::time::timeout(Duration::from_secs(2), child.wait()).await.is_err() {
                            group.signal(Signal::SIGKILL);
                            let _ = child.wait().await;
                        }
                        group.0 = None;
                        return Err(stop);
                    }
                    self.flush_progress();
                    if status.is_none() {
                        status = child.try_wait().map_err(|error| self.rclone_failure(path, error.to_string()))?;
                    }
                }
            }
            if let Some(status) = status.filter(|_| out_eof && err_eof) {
                group.0 = None;
                if !status.success() && strict {
                    if last_error.is_empty() {
                        last_error =
                            String::from_utf8_lossy(if line.is_empty() { &output } else { &line })
                                .chars()
                                .take(2048)
                                .collect();
                    }
                    return Err(self.rclone_failure(path, format!("{status}: {last_error}")));
                }
                if !status.success() {
                    tracing::warn!(%status, "rclone metadata cleanup failed");
                }
                self.checkpoint().await?;
                return Ok(output);
            }
        }
    }
}

/// Stats are JSON objects, not terminal text. Selected-item counts stay separate from checks.
fn apply_stats(progress: &mut crate::Progress, value: &serde_json::Value, base: u64) {
    let Some(stats) = value.get("stats") else {
        return;
    };
    let number = |key: &str| stats.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
    progress.bytes_done = base.saturating_add(number("bytes"));
    progress.bytes_total = base
        .saturating_add(number("totalBytes"))
        .max(progress.bytes_done);
    if let Some(status) = &mut progress.rclone {
        status.phase = "syncing".into();
        status.checks = number("checks");
        status.transfers = number("transfers");
        status.total_transfers = number("totalTransfers");
        status.deletes = number("deletes");
        status.errors = number("errors");
        status.bytes = number("bytes");
        status.total_bytes = number("totalBytes");
        status.elapsed_seconds = stats
            .get("elapsedTime")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as u64;
        status.bytes_per_second = stats.get("speed").and_then(|v| v.as_f64()).unwrap_or(0.0) as u64;
    }
    if let Some(file) = stats
        .get("transferring")
        .and_then(|v| v.as_array())
        .and_then(|files| files.first())
    {
        progress.file_bytes_done = file.get("bytes").and_then(|v| v.as_u64()).unwrap_or(0);
        progress.file_bytes_total = file.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        if let Some(name) = file.get("name").and_then(|v| v.as_str()) {
            progress.current = Some(rc_vfs::VfsPath::local(name));
        }
    }
}

#[cfg(test)]
#[path = "process_tests.rs"]
mod tests;
