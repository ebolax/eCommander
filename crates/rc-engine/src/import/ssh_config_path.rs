//! Which file the ssh_config import may read (RC-050-06): `<home>/.ssh/config` or a file below
//! `<home>/.ssh/config.d/`, nothing else - for the local user's home.
//!
//! The rule is checked on the canonical path, so neither `..` nor a link leads out of it. Any
//! other file would hand its content to the caller - an MCP agent among them - as hosts and
//! warnings. What the configuration itself includes may lie elsewhere, as in OpenSSH; the
//! parser's key guard (`ssh_config::guard`) still keeps every key out.

use std::path::{Component, Path, PathBuf};

use super::ssh_config::SshConfigContext;

/// The home whose configuration `path` is, when it is one of the files the import reads.
#[must_use]
pub fn config_home(path: &Path, local_home: Option<&Path>) -> Option<PathBuf> {
    if !path.is_absolute()
        || path
            .components()
            .any(|component| component == Component::ParentDir)
    {
        return None;
    }
    let home = local_home?;
    is_config_of(path, home).then(|| home.to_path_buf())
}

/// Whether `path` is `<home>/.ssh/config` or lies below `<home>/.ssh/config.d/`.
fn is_config_of(path: &Path, home: &Path) -> bool {
    let ssh = home.join(".ssh");
    let drop_in = ssh.join("config.d");
    path == ssh.join("config") || (path.starts_with(&drop_in) && path != drop_in)
}

/// The context to read a configuration of `home` in: its `.ssh` directory, and the local user
/// when it is the local home, else the home directory's name.
#[must_use]
pub fn context_for(home: &Path, local_home: Option<&Path>, local_user: &str) -> SshConfigContext {
    let user = if local_home == Some(home) {
        local_user.to_owned()
    } else {
        home.file_name().map_or_else(
            || local_user.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    };
    SshConfigContext::new(home, user)
}
