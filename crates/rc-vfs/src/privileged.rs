//! On-demand local file authorization. The GUI approves each job; a root helper owns
//! one authenticated connection until this application exits. No password enters Rust.

mod session;
mod transport;
mod wait;
mod worker;
pub(crate) use transport::rename_exclusive;
pub(crate) use wait::timed;

use crate::{LinkKind, Result, SetAttributes, VfsError, recover::LockOrRecover as _};
use serde::{Deserialize, Serialize};
use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::{Mutex as AsyncMutex, mpsc, oneshot};

/// The filesystem action shown by the GUI's localized consent dialog.
#[derive(Debug, Clone, Copy)]
pub enum Action {
    Read,
    Write,
    MakeDirectory,
    Move,
    Delete,
    Trash,
    Link,
    Metadata,
}

#[derive(Debug, Clone)]
pub struct Prompt {
    pub path: PathBuf,
    pub action: Action,
    answer: Arc<Mutex<Option<oneshot::Sender<(bool, bool)>>>>,
}
impl Prompt {
    pub fn pending(&self) -> bool {
        self.answer
            .lock_or_recover("admin.prompt")
            .as_ref()
            .is_some_and(|tx| !tx.is_closed())
    }
    /// Reply once. `all` covers only the current operation, never future jobs.
    pub fn answer(&self, approved: bool, all: bool) {
        if let Some(tx) = self.answer.lock_or_recover("admin.prompt").take() {
            let _ = tx.send((approved, all));
        }
    }
}
struct Prompts {
    tx: mpsc::UnboundedSender<Prompt>,
    rx: AsyncMutex<mpsc::UnboundedReceiver<Prompt>>,
}
static PROMPTS: OnceLock<Prompts> = OnceLock::new();
tokio::task_local! { static APPROVED: Arc<AtomicBool>; }

/// Enable interactive authorization only in the GUI, after startup completes.
pub fn enable() {
    PROMPTS.get_or_init(|| {
        let (tx, rx) = mpsc::unbounded_channel();
        Prompts {
            tx,
            rx: AsyncMutex::new(rx),
        }
    });
}
pub async fn operation<T>(
    consent: Arc<AtomicBool>,
    work: impl Future<Output = T>,
    cancelled: impl Future<Output = ()>,
) -> T {
    let (stop, receiver) = tokio::sync::watch::channel(false);
    let work = APPROVED.scope(consent, wait::CANCELLED.scope(receiver, work));
    tokio::pin!(work);
    tokio::select! {
        biased;
        result = &mut work => result,
        () = cancelled => {
            stop.send_replace(true);
            work.await
        }
    }
}
pub async fn next_prompt() -> Option<Prompt> {
    PROMPTS.get()?.rx.lock().await.recv().await
}
/// A fresh consent boundary for each command or queued job. Nested dispatch retains it.
pub async fn scope<T>(work: impl Future<Output = T>) -> T {
    if APPROVED.try_with(|_| ()).is_ok() {
        work.await
    } else {
        APPROVED.scope(Arc::new(AtomicBool::new(false)), work).await
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum Request {
    Open {
        path: PathBuf,
        mode: u8,
    },
    Mkdir {
        path: PathBuf,
        recursive: bool,
    },
    Rename {
        from: PathBuf,
        to: PathBuf,
        exclusive: bool,
    },
    Remove {
        path: PathBuf,
        directory: bool,
        recursive: bool,
    },
    Modified {
        path: PathBuf,
        time: std::time::SystemTime,
    },
    Created {
        original: PathBuf,
        replacement: PathBuf,
    },
    Attributes {
        path: PathBuf,
        change: SetAttributes,
    },
    Properties {
        path: PathBuf,
        change: crate::PropertyChange,
    },
    Link {
        path: PathBuf,
        target: PathBuf,
        kind: LinkKind,
    },
    Sync {
        path: PathBuf,
    },
    Trash {
        path: PathBuf,
        folder: PathBuf,
    },
}
impl Request {
    fn action(&self) -> Action {
        match self {
            Self::Open { mode: 0, .. } => Action::Read,
            Self::Open { .. } => Action::Write,
            Self::Mkdir { .. } => Action::MakeDirectory,
            Self::Rename { .. } => Action::Move,
            Self::Remove { .. } => Action::Delete,
            Self::Trash { .. } => Action::Trash,
            Self::Link { .. } => Action::Link,
            _ => Action::Metadata,
        }
    }
}
/// Escalate only an actual local permission error; all other errors retain their meaning.
pub(crate) async fn retry<T>(
    result: Result<T>,
    path: &Path,
    request: Request,
    convert: impl FnOnce(Option<std::fs::File>) -> Result<T>,
) -> Result<T> {
    match result {
        Err(VfsError::PermissionDenied { .. })
            if PROMPTS.get().is_some() && APPROVED.try_with(|_| ()).is_ok() => {}
        other => return other,
    }
    let _waiting = wait::Waiting::new();
    let live = wait::Live::new();
    let active = live.0.clone();
    let authorized = async {
        approve(path, request.action(), &PROMPTS.get().expect("enabled").tx).await?;
        let shown = path.to_path_buf();
        use crate::recover::LogPanic as _;
        let file = tokio::task::spawn_blocking(move || session::request(request, &active))
            .await
            .log_panic("admin.request")
            .map_err(|err| VfsError::from_io(std::io::Error::other(err), &shown))?
            .map_err(|err| {
                if err.kind() == std::io::ErrorKind::Interrupted {
                    VfsError::Cancelled {
                        path: shown.clone(),
                    }
                } else {
                    VfsError::from_io(err, &shown)
                }
            })?;
        Ok(file)
    };
    let file = tokio::select! {
        biased;
        () = wait::cancelled() => return Err(VfsError::Cancelled {path: path.into()}),
        file = authorized => file?,
    };
    convert(file)
}

async fn approve(
    path: &Path,
    action: Action,
    prompts: &mpsc::UnboundedSender<Prompt>,
) -> Result<()> {
    let granted = APPROVED
        .try_with(|yes| yes.load(Ordering::Relaxed))
        .unwrap_or(false);
    if !granted {
        let (tx, rx) = oneshot::channel();
        let prompt = Prompt {
            path: path.into(),
            action,
            answer: Arc::new(Mutex::new(Some(tx))),
        };
        if prompts.send(prompt).is_err() {
            return Err(VfsError::Cancelled { path: path.into() });
        }
        let (yes, all) = tokio::select! {
            biased;
            () = wait::cancelled() => (false, false),
            answer = rx => answer.unwrap_or((false, false)),
        };
        if !yes {
            return Err(VfsError::Cancelled { path: path.into() });
        }
        if all {
            let _ = APPROVED.try_with(|yes| yes.store(true, Ordering::Relaxed));
        }
    }
    Ok(())
}

pub(crate) async fn unit(result: Result<()>, path: &Path, request: Request) -> Result<()> {
    retry(result, path, request, |_| Ok(())).await
}
/// Used by the local Trash implementation after its native call is refused. The helper
/// only renames into the user's Trash; it never substitutes permanent deletion.
pub fn trash_permission_denied(path: &Path) -> bool {
    path.parent().is_some_and(|parent| {
        matches!(
            nix::unistd::access(parent, nix::unistd::AccessFlags::W_OK),
            Err(nix::errno::Errno::EACCES | nix::errno::Errno::EPERM)
        )
    })
}
pub async fn trash(path: &Path) -> Result<()> {
    let home =
        std::env::var_os("HOME").ok_or_else(|| VfsError::PermissionDenied { path: path.into() })?;
    let folder = PathBuf::from(home).join(".Trash");
    unit(
        Err(VfsError::PermissionDenied { path: path.into() }),
        path,
        Request::Trash {
            path: path.into(),
            folder,
        },
    )
    .await
}
/// Hidden binary entry point; called before initializing the GUI, database or logging.
pub fn helper_entry() -> Option<i32> {
    worker::entry()
}
/// Drop the privileged connection before shutting down the application runtime.
pub fn shutdown() {
    session::shutdown();
}

#[cfg(test)]
#[path = "privileged_tests.rs"]
mod tests;
