//! Stage the admitted VFS members privately, then let the configured RAR executable encode them.
//! Only staging paths reach the process; it never discovers unplanned files on source backends.

use std::{
    fs::{File, FileTimes, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Component, Path},
    process::{Child, Command, Stdio},
    time::Duration,
};

use super::write::{Feed, Member, MemberKind, Spec};
use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};

pub(super) fn write(spec: &Spec, feed: &Feed) -> io::Result<super::volume_writer::Ready> {
    let executable = spec
        .rar_command
        .as_ref()
        .ok_or_else(|| io::Error::other("RAR command path is not configured"))?;
    let staging = tempfile::tempdir()?;
    let input = staging.path().join("input");
    std::fs::create_dir(&input)?;
    let _restore = stage(&input, &spec.members, feed)?;
    let archive = staging.path().join("output.rar");
    let mut log = tempfile::tempfile()?;
    let mut command = Command::new(executable);
    command
        .env_remove("RAR")
        .current_dir(&input)
        .process_group(0)
        .args(["a", "-cfg-", "-y", "-ol", "-r", "-t", "-idq", "-@"])
        .arg(format!("-m{}", spec.level.min(5)))
        .arg(if spec.solid { "-s" } else { "-s-" });
    if spec.password.is_some() {
        command.arg("-hp");
    }
    if let Some(size) = spec.volume_size {
        command.arg(format!("-v{size}b"));
    }
    command
        .arg("--")
        .arg(&archive)
        .arg(".")
        .stdin(if spec.password.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(if spec.password.is_some() {
            Stdio::null()
        } else {
            Stdio::from(log.try_clone()?)
        })
        .stderr(if spec.password.is_some() {
            Stdio::null()
        } else {
            Stdio::from(log.try_clone()?)
        });
    feed.checkpoint()?;
    let mut child = Running {
        child: command.spawn()?,
        reaped: false,
    };
    if let Some(password) = &spec.password {
        use secrecy::ExposeSecret as _;
        let mut input = child
            .child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("RAR password pipe is missing"))?;
        // RAR supports redirected password prompts. No password appears in argv, environment,
        // temporary files or serialized metadata. Redirected input needs one password line.
        input.write_all(password.expose_secret().as_bytes())?;
        input.write_all(b"\n")?;
    }
    let result = wait(&mut child, feed)?;
    if !result.success() {
        let size = log.seek(SeekFrom::End(0))?;
        log.seek(SeekFrom::Start(size.saturating_sub(8192)))?;
        let mut details = String::new();
        let mut bytes = Vec::new();
        log.read_to_end(&mut bytes)?;
        details.push_str(&String::from_utf8_lossy(&bytes));
        if spec.password.is_some() {
            // Even a misconfigured wrapper could echo stdin. Never publish its output for an
            // encrypted job, including a password truncated at the diagnostic tail boundary.
            details = "[redacted]".into();
        }
        return Err(io::Error::other(format!(
            "RAR exited with {result}: {}",
            details.trim()
        )));
    }
    feed.checkpoint()?;
    super::rar_output::prepare(spec, staging.path(), &archive, feed)
}

pub(crate) fn stage(
    root: &Path,
    members: &[Member],
    feed: &Feed,
) -> io::Result<RestoreDirectories> {
    let mut restore = RestoreDirectories(Vec::new());
    for member in members {
        feed.checkpoint()?;
        let path = Path::new(&member.name);
        if path.as_os_str().is_empty()
            || path
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(io::Error::other("unsafe RAR member name"));
        }
        let path = root.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        match member.kind {
            MemberKind::Dir => {
                std::fs::create_dir_all(&path)?;
                restore.0.push(path.clone());
            }
            MemberKind::File => {
                let mut output = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)?;
                io::copy(&mut feed.open(member)?, &mut output)?;
                metadata(&path, member)?;
            }
            MemberKind::Link(_) => {}
        }
    }
    // Create symlinks last, so later staging writes cannot follow them outside the private tree.
    for member in members {
        if let MemberKind::Link(target) = &member.kind {
            feed.checkpoint()?;
            let path = root.join(&member.name);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::os::unix::fs::symlink(target, path)?;
        }
    }
    for member in members
        .iter()
        .rev()
        .filter(|member| member.kind == MemberKind::Dir)
    {
        feed.checkpoint()?;
        metadata(&root.join(&member.name), member)?;
    }
    Ok(restore)
}

/// Restore write access before TempDir removes source directories staged with read-only modes.
pub(crate) struct RestoreDirectories(Vec<std::path::PathBuf>);
impl Drop for RestoreDirectories {
    fn drop(&mut self) {
        for path in &self.0 {
            if let Err(error) =
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            {
                tracing::warn!(%error, path = %path.display(), "RAR staging directory permissions could not be restored");
            }
        }
    }
}

fn metadata(path: &Path, member: &Member) -> io::Result<()> {
    if let Some(modified) = member.modified {
        File::open(path)?.set_times(FileTimes::new().set_modified(modified))?;
    }
    if let Some(mode) = member.mode {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}

/// Updates share the packer's cancellation and pause handling.
pub(crate) fn run_update(command: &mut Command, feed: &Feed) -> io::Result<()> {
    feed.checkpoint()?;
    let mut child = Running {
        child: command
            .env_remove("RAR")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
        reaped: false,
    };
    let status = wait(&mut child, feed)?;
    if !status.success() {
        return Err(io::Error::other(format!("RAR update exited with {status}")));
    }
    feed.checkpoint()
}

struct Running {
    child: Child,
    reaped: bool,
}

impl Drop for Running {
    fn drop(&mut self) {
        if !self.reaped {
            if let Ok(pid) = i32::try_from(self.child.id()) {
                let _ = killpg(Pid::from_raw(pid), Signal::SIGKILL);
            }
            if let Err(error) = self.child.wait() {
                tracing::warn!(%error, "RAR process could not be reaped");
            }
        }
    }
}

fn wait(child: &mut Running, feed: &Feed) -> io::Result<std::process::ExitStatus> {
    let pid = Pid::from_raw(i32::try_from(child.child.id()).map_err(io::Error::other)?);
    let mut stopped = false;
    loop {
        if feed.control().is_cancelled() {
            return Err(io::Error::other("RAR packing cancelled"));
        }
        if let Some(status) = child.child.try_wait()? {
            child.reaped = true;
            return Ok(status);
        }
        let paused = feed.control().is_paused();
        if paused != stopped {
            match killpg(
                pid,
                if paused {
                    Signal::SIGSTOP
                } else {
                    Signal::SIGCONT
                },
            ) {
                Ok(()) => stopped = paused,
                Err(nix::errno::Errno::ESRCH) => {} // Exited between try_wait and signal.
                Err(error) => return Err(io::Error::other(error)),
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[cfg(test)]
#[path = "rar_tests.rs"]
mod tests;
