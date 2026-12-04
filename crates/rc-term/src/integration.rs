//! The shell integration the app hands a shell at its start (RC-040-04): a few lines that report
//! the folder (OSC 7, OSC 9;9) and mark the prompt (OSC 133) before every prompt, so the panel
//! can follow the shell and the shell the panel (`cwd_sync.rs`).
//!
//! Nothing is typed into the shell for this; each shell gets it through its own start-up:
//! - bash: `PROMPT_COMMAND` evaluates `bash.sh` from a variable;
//! - zsh: `ZDOTDIR` points at a folder of the app's with `zsh.zsh` as `.zshenv`, which hands
//!   `ZDOTDIR` back before zsh reads the user's own files.
//!
//! The snippets are documented for adding by hand (the wiki's terminal page); a shell without
//! them simply does not follow, and the app types nothing into it.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::{
    DEFAULT_SCROLLBACK, LocalCommand, SessionOptions, ShellProfile, ShellSyntax, TermError,
    TermId, TermSession, TermSize, spawn_local,
};

/// bash's snippet.
pub const BASH_SNIPPET: &str = include_str!("integration/bash.sh");
/// zsh's snippet, a `.zshenv`.
pub const ZSH_SNIPPET: &str = include_str!("integration/zsh.zsh");

/// The variable that holds bash's snippet.
const BASH_VARIABLE: &str = "RC_SHELL_INTEGRATION";
/// What `PROMPT_COMMAND` runs.
const BASH_PROMPT_COMMAND: &str = "eval \"$RC_SHELL_INTEGRATION\"";
/// The variable that hands a shell its session's nonce; the snippets append `;rc=<nonce>` to
/// every mark they write.
pub const NONCE_VARIABLE: &str = "RC_SHELL_NONCE";

/// The variables of this process the integration builds on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InheritedEnv {
    /// `PROMPT_COMMAND` (bash).
    pub prompt_command: Option<String>,
    /// `ZDOTDIR` (zsh).
    pub zdotdir: Option<String>,
}

impl InheritedEnv {
    /// This process's environment.
    #[must_use]
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        Self {
            prompt_command: var("PROMPT_COMMAND"),
            zdotdir: var("ZDOTDIR"),
        }
    }
}

/// What a shell starts with to have the integration: arguments after its own, variables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Integration {
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// The session's nonce, which every mark of the snippets carries (`;rc=<nonce>`): a mark in
    /// a program's output - a server's, a file's - carries none and is ignored, so it cannot make
    /// the app type a `cd` into whatever runs (RC-040-04).
    pub nonce: String,
}

/// A new nonce: 16 random bytes as 32 hex digits.
fn new_nonce() -> String {
    use rand::RngExt as _;
    let bytes: [u8; 16] = rand::rng().random();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Integration {
    /// For the local shell of profile id `shell`; `zsh_dir` is the folder [`zsh_dotdir`]
    /// wrote. `None` for a shell without one (sh, fish, other shells, zsh without its folder).
    #[must_use]
    pub fn local(shell: &str, inherited: &InheritedEnv, zsh_dir: Option<&Path>) -> Option<Self> {
        let nonce = new_nonce();
        let mut env = vec![(NONCE_VARIABLE.to_owned(), nonce.clone())];
        let args = match shell {
            "bash" => {
                env.extend(bash_env(inherited));
                Vec::new()
            }
            "zsh" => {
                let dir = zsh_dir?;
                env.push(("ZDOTDIR".to_owned(), dir.to_string_lossy().into_owned()));
                if let Some(own) = &inherited.zdotdir {
                    env.push(("RC_USER_ZDOTDIR".to_owned(), own.clone()));
                }
                Vec::new()
            }
            _ => return None,
        };
        Some(Self { args, env, nonce })
    }

    /// `command` with the integration added.
    pub fn apply(&self, command: &mut LocalCommand) {
        command.args.extend(self.args.iter().cloned());
        command.env.extend(self.env.iter().cloned());
    }
}

/// bash's variables: the snippet, and `PROMPT_COMMAND` evaluating it before the user's own.
fn bash_env(inherited: &InheritedEnv) -> Vec<(String, String)> {
    let prompt_command = match &inherited.prompt_command {
        Some(own) => format!("{BASH_PROMPT_COMMAND};{own}"),
        None => BASH_PROMPT_COMMAND.to_owned(),
    };
    vec![
        (BASH_VARIABLE.to_owned(), unix_lines(BASH_SNIPPET)),
        ("PROMPT_COMMAND".to_owned(), prompt_command),
    ]
}

/// `text` with LF line ends, whatever a checkout made of the file.
fn unix_lines(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Writes zsh's `.zshenv` into `base/zsh` (a folder only the user can read, under the app's
/// data folder) when it is missing or differs; the folder for `ZDOTDIR`.
///
/// # Errors
///
/// The folder or the file cannot be written.
pub fn zsh_dotdir(base: &Path) -> io::Result<PathBuf> {
    let dir = base.join("zsh");
    fs::create_dir_all(&dir)?;
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    }
    let file = dir.join(".zshenv");
    let content = unix_lines(ZSH_SNIPPET);
    if fs::read_to_string(&file).ok().as_deref() != Some(content.as_str()) {
        fs::write(&file, content)?;
    }
    Ok(dir)
}

impl TermSession {
    /// A local shell of `profile` in a new PTY, with `integration` when given; the session
    /// follows the panel in the syntax of the profile's shell. `end_programs` is
    /// [`LocalCommand::end_programs_on_close`].
    ///
    /// # Errors
    ///
    /// [`TermError::Pty`] when the PTY cannot be opened or the shell not started.
    pub fn open_local_with(
        id: TermId,
        profile: &ShellProfile,
        cwd: PathBuf,
        size: TermSize,
        integration: Option<&Integration>,
        end_programs: bool,
    ) -> Result<Self, TermError> {
        let mut command = LocalCommand {
            program: profile.program.clone(),
            args: profile.args.clone(),
            cwd: Some(cwd.clone()),
            env: Vec::new(),
            end_programs_on_close: end_programs,
        };
        if let Some(integration) = integration {
            integration.apply(&mut command);
        }
        let spawned = spawn_local(&command, size)?;
        let title = profile
            .program
            .file_name()
            .map_or_else(|| profile.id.clone(), |name| name.to_string_lossy().into());
        let session = Self::start(
            id,
            spawned,
            SessionOptions {
                title,
                shell: profile.id.clone(),
                cwd,
                size,
                scrollback: DEFAULT_SCROLLBACK,
            },
        );
        let mut sync = session.sync();
        sync.configure(ShellSyntax::of(&profile.id));
        sync.require_nonce(integration.map(|integration| integration.nonce.clone()));
        drop(sync);
        Ok(session)
    }
}

#[cfg(test)]
#[path = "integration_tests.rs"]
mod tests;
