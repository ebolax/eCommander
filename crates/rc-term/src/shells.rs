//! Which local shells this machine has, in the order the app offers them; the first is the
//! default: the login shell from `$SHELL`, then `bash`, `zsh` and `sh` from `PATH`. Only absolute
//! `PATH` entries count: a relative one is read against whatever folder the app runs in.
//!
//! The decision reads a [`ShellEnv`] rather than the process's own environment, so it is tested
//! with a fake `PATH` (RC-080-43). Windows' PowerShell and `cmd.exe` - taken from
//! `%SystemRoot%\System32` first, never by a bare name, so a program early on `PATH` is not the
//! shell - went with the platform support.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// A shell the app can start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellProfile {
    /// Stable id: `bash`, `zsh`, `sh`, `fish`, or the file name of another login shell.
    pub id: String,
    /// The i18n key of its name: `terminal.shell.<id>`, `terminal.shell.other` for a shell the
    /// catalogue does not name.
    pub label_key: String,
    /// The program, a full path.
    pub program: PathBuf,
    pub args: Vec<String>,
}

impl ShellProfile {
    fn new(id: &str, program: PathBuf, args: &[&str]) -> Self {
        let label_key = if NAMED_SHELLS.contains(&id) {
            format!("terminal.shell.{id}")
        } else {
            "terminal.shell.other".to_owned()
        };
        Self {
            id: id.to_owned(),
            label_key,
            program,
            // GUI launches inherit launchd's environment, so login startup files must set
            // the user's PATH (for example Homebrew in ~/.zprofile), just as in Terminal.app.
            // Unknown shells keep their own defaults rather than receiving an unknown flag.
            args: NAMED_SHELLS
                .contains(&id)
                .then_some("-l")
                .into_iter()
                .chain(args.iter().copied())
                .map(str::to_owned)
                .collect(),
        }
    }
}

/// The shells the i18n catalogue has a name for.
const NAMED_SHELLS: &[&str] = &["bash", "fish", "sh", "zsh"];

/// What detection reads from the environment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellEnv {
    /// `PATH`.
    pub path: Option<OsString>,
    /// `SHELL`.
    pub shell: Option<OsString>,
}

impl ShellEnv {
    /// This process's environment.
    #[must_use]
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
        Self {
            path: var("PATH"),
            shell: var("SHELL"),
        }
    }
}

/// The shells of this machine.
#[must_use]
pub fn local_shells() -> Vec<ShellProfile> {
    detect_shells(&ShellEnv::from_env())
}

/// The shells `env` offers; never empty, the default first.
#[must_use]
pub fn detect_shells(env: &ShellEnv) -> Vec<ShellProfile> {
    let mut shells: Vec<ShellProfile> = Vec::new();
    if let Some(login) = env.shell.as_ref().map(PathBuf::from)
        && login.is_absolute()
        && is_program(&login)
        && let Some(id) = login
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    {
        shells.push(ShellProfile::new(&id, login, &[]));
    }
    for name in ["bash", "zsh", "sh"] {
        if shells.iter().any(|shell| shell.id == name) {
            continue;
        }
        if let Some(program) = on_path(env, name) {
            shells.push(ShellProfile::new(name, program, &[]));
        }
    }
    if shells.is_empty() {
        shells.push(ShellProfile::new("sh", PathBuf::from("/bin/sh"), &[]));
    }
    shells
}

/// `name` in the first absolute `PATH` directory that has it; an empty or relative entry is
/// passed over.
pub(crate) fn on_path(env: &ShellEnv, name: &str) -> Option<PathBuf> {
    let path = env.path.as_ref()?.to_string_lossy().into_owned();
    path.split(':')
        .map(Path::new)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| is_program(candidate))
}

/// Whether `path` is a file this system would run.
pub(crate) fn is_program(path: &Path) -> bool {
    path.is_file() && is_executable(path)
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    path.metadata()
        .is_ok_and(|metadata| metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
#[path = "shells_tests.rs"]
mod tests;
