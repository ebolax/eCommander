//! A session's folder between the shell and the panel (RC-040-04): the folder the shell reports
//! (OSC 7, OSC 9;9), where its prompt stands (OSC 133), and the `cd` that follows the panel.
//!
//! The one rule above all: the app types into a shell only when the shell has marked that it
//! waits at an empty prompt. A shell that never marked its prompt (no shell integration) gets
//! nothing, ever; while a command runs, or while something is typed on the command line, the
//! `cd` waits and is typed at the next prompt. The prompt counts as left as soon as a line is
//! entered (Enter in the session's input), so even a shell that marks only the prompt's start
//! a shell that marks only the start of its prompt) never gets the `cd` into a program it
//! started.
//!
//! [`CwdSync`] is the state alone, without a terminal, so the rules are tested directly; the
//! session ([`TermSession::follow`]) feeds it the program's OSC payloads and its input, and
//! writes what it decides while holding it, so a key typed meanwhile cannot slip between the
//! check and the `cd`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    ShellSyntax, TermError, TermSession, cd_line,
    osc::{OscEvent, PromptMark, parse_osc},
    panel_to_shell_path, shell_to_panel_path,
};

/// Where a shell's prompt stands, from its OSC 133 marks and the input it got.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptState {
    /// The shell never marked its prompt: no shell integration, nothing is typed into it.
    #[default]
    Unknown,
    /// It waits at its prompt.
    AtPrompt,
    /// A line was entered: a command or a program runs until the next prompt.
    Running,
}

/// Why the shell is not (yet) in the panel's folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowStatus {
    /// The shell does not mark its prompt; the `cd` waits for a mark that may never come.
    NoIntegration,
    /// A program runs; the `cd` follows at the next prompt.
    Running,
    /// Something is typed on the command line; the `cd` follows at the prompt after it.
    LineNotEmpty,
    /// The shell cannot be sent there: a name the shell cannot be given safely, or a shell the
    /// app does not type into.
    Unreachable,
}

/// What a request to follow a folder came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "result", content = "reason")]
pub enum FollowOutcome {
    /// The shell is there already.
    Already,
    /// The `cd` was typed.
    Sent,
    /// The `cd` waits for the next prompt.
    Waiting(FollowStatus),
    /// Nothing is sent, now or later.
    Unreachable,
}

/// What OSC payloads changed: viewers hear of it.
#[derive(Debug, Default)]
pub(crate) struct Changes {
    pub folder: bool,
    /// The prompt state or the follow status.
    pub prompt: bool,
    /// A waiting `cd`, typed now.
    pub write: Option<Vec<u8>>,
    /// The shell marked its prompt after a line the person entered: a command has ended, and
    /// what it did to the folders may show (RC-110-02). A `cd` the app typed is no such line.
    pub returned: bool,
}

/// The folder and prompt of one session.
#[derive(Debug)]
pub(crate) struct CwdSync {
    syntax: Option<ShellSyntax>,
    hosts: Vec<String>,
    /// The nonce of the integration the app started the shell with: only a payload ending in
    /// `;rc=<nonce>` counts then, so a mark in a program's output - a server's, a file's -
    /// moves no panel and types no `cd` (RC-040-04). `None` for a shell without the app's
    /// integration (a snippet added by hand, a server's shell): every mark counts, as before.
    nonce: Option<String>,
    /// The folder the session started in, or where the app last sent it.
    folder: PathBuf,
    /// The folder the shell last reported, as it named it.
    reported: Option<String>,
    prompt: PromptState,
    /// Something was typed since the last Enter.
    dirty: bool,
    /// A line was entered since the last prompt mark ([`Changes::returned`]).
    entered: bool,
    /// The panel folder a `cd` waits to go to.
    pending: Option<PathBuf>,
    status: Option<FollowStatus>,
}

impl CwdSync {
    /// A session started in `folder`, of a shell the app does not type into until
    /// [`Self::configure`]; `hosts` are this machine's names for OSC 7.
    pub fn new(folder: PathBuf, hosts: Vec<String>) -> Self {
        Self {
            syntax: None,
            hosts,
            nonce: None,
            folder,
            reported: None,
            prompt: PromptState::Unknown,
            dirty: false,
            entered: false,
            pending: None,
            status: None,
        }
    }

    /// The shell's syntax; `None` for a shell the app never types into.
    pub fn configure(&mut self, syntax: Option<ShellSyntax>) {
        self.syntax = syntax;
    }

    /// Requires every payload to carry `nonce` (the integration's), or - `None` - none.
    pub fn require_nonce(&mut self, nonce: Option<String>) {
        self.nonce = nonce;
    }

    /// `payload` without its nonce, when it carries the one required; all of it when none is.
    fn vouched<'a>(&self, payload: &'a [u8]) -> Option<&'a [u8]> {
        let Some(nonce) = &self.nonce else {
            return Some(payload);
        };
        let suffix = format!(";rc={nonce}");
        payload.strip_suffix(suffix.as_bytes())
    }

    /// The folder the shell last reported, as a panel's folder.
    pub fn reported(&self) -> Option<PathBuf> {
        self.reported
            .as_deref()
            .and_then(shell_to_panel_path)
    }

    /// The best known folder: the reported one, else where it started or was sent.
    pub fn current(&self) -> PathBuf {
        self.reported().unwrap_or_else(|| self.folder.clone())
    }

    /// Whether the shell may stay where it is for the panel folder `target`: it is there already.
    pub fn fits(&self, target: &Path) -> bool {
        same_folder(&self.current(), target)
    }

    /// Records the folder without telling the shell.
    pub fn set_folder(&mut self, folder: &Path) {
        folder.clone_into(&mut self.folder);
        self.reported = None;
    }

    pub fn prompt(&self) -> PromptState {
        self.prompt
    }

    pub fn status(&self) -> Option<FollowStatus> {
        self.status
    }

    /// One OSC payload of the program's output.
    pub fn on_payload(&mut self, payload: &[u8], changes: &mut Changes) {
        let Some(payload) = self.vouched(payload) else {
            return;
        };
        match parse_osc(payload, &self.hosts) {
            Some(OscEvent::Folder(folder)) => {
                if self.reported.as_deref() != Some(folder.as_str()) {
                    self.reported = Some(folder);
                    changes.folder = true;
                }
            }
            Some(OscEvent::Prompt(PromptMark::PromptStart | PromptMark::InputStart)) => {
                changes.prompt |= self.set_prompt(PromptState::AtPrompt);
                changes.returned |= std::mem::take(&mut self.entered);
                if let Some(target) = self.pending.take() {
                    let before = self.status;
                    let (_, line) = self.attempt(target);
                    changes.prompt |= before != self.status;
                    if line.is_some() {
                        changes.write = line;
                    }
                }
            }
            Some(OscEvent::Prompt(PromptMark::CommandStart)) => {
                changes.prompt |= self.set_prompt(PromptState::Running);
            }
            Some(OscEvent::Prompt(PromptMark::CommandEnd)) | None => {}
        }
    }

    /// Input for the program, as typed or pasted: Enter leaves the prompt, Ctrl+C empties the
    /// line, anything else is on the line.
    pub fn on_input(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            match byte {
                b'\r' | b'\n' => {
                    self.dirty = false;
                    self.entered = true;
                    if self.prompt == PromptState::AtPrompt {
                        self.prompt = PromptState::Running;
                    }
                }
                0x03 => self.dirty = false,
                _ => self.dirty = true,
            }
        }
    }

    /// The shell should be in the panel folder `target`: the `cd` to type now, or why not.
    pub fn follow(&mut self, target: &Path) -> (FollowOutcome, Option<Vec<u8>>) {
        self.pending = None;
        self.attempt(target.to_path_buf())
    }

    fn attempt(&mut self, target: PathBuf) -> (FollowOutcome, Option<Vec<u8>>) {
        if same_folder(&self.current(), &target) {
            self.status = None;
            return (FollowOutcome::Already, None);
        }
        let line = self.syntax.and_then(|syntax| {
            panel_to_shell_path(&target).and_then(|path| cd_line(syntax, &path))
        });
        let Some(line) = line else {
            self.status = Some(FollowStatus::Unreachable);
            return (FollowOutcome::Unreachable, None);
        };
        let wait = match (self.prompt, self.dirty) {
            (PromptState::Unknown, _) => Some(FollowStatus::NoIntegration),
            (PromptState::Running, _) => Some(FollowStatus::Running),
            (PromptState::AtPrompt, true) => Some(FollowStatus::LineNotEmpty),
            (PromptState::AtPrompt, false) => None,
        };
        if let Some(wait) = wait {
            self.pending = Some(target);
            self.status = Some(wait);
            return (FollowOutcome::Waiting(wait), None);
        }
        self.status = None;
        self.prompt = PromptState::Running;
        self.folder = target;
        self.reported = None;
        (FollowOutcome::Sent, Some(line.into_bytes()))
    }

    /// Whether the state changed.
    fn set_prompt(&mut self, prompt: PromptState) -> bool {
        let changed = self.prompt != prompt;
        self.prompt = prompt;
        changed
    }
}

/// Whether two panel folders are the same, ignoring a trailing separator. A root keeps its one
/// slash, so `/` and `//` name one folder while `/Volumes` and `/Volumes/` do too.
fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.to_str(), b.to_str()) {
        (Some(a), Some(b)) => {
            let trim = |text: &str| -> String {
                let trimmed = text.trim_end_matches('/');
                if trimmed.is_empty() {
                    text.to_owned()
                } else {
                    trimmed.to_owned()
                }
            };
            trim(a) == trim(b)
        }
        _ => a == b,
    }
}

impl TermSession {
    /// The shell should go to the panel folder `folder`: the `cd` is typed now when the shell
    /// waits at an empty prompt, kept for its next prompt when it does not, and never typed
    /// into a shell that does not mark its prompt.
    ///
    /// # Errors
    ///
    /// [`TermError::Exited`] once the program has ended, or the back end's own failure.
    pub fn follow(&self, folder: &Path) -> Result<FollowOutcome, TermError> {
        if self.state().is_exited() {
            return Err(TermError::Exited);
        }
        let mut sync = self.sync();
        let (outcome, line) = sync.follow(folder);
        if let Some(line) = line {
            // Written while the state is held: no key can come between the check and the `cd`.
            self.backend().write(line)?;
        }
        Ok(outcome)
    }

    /// Whether the shell is already in the panel folder `folder`.
    #[must_use]
    pub fn fits_folder(&self, folder: &Path) -> bool {
        self.sync().fits(folder)
    }

    /// The folder the shell last reported (OSC 7 or OSC 9;9), as a panel's folder.
    #[must_use]
    pub fn reported_folder(&self) -> Option<PathBuf> {
        self.sync().reported()
    }

    /// Where the shell's prompt stands.
    #[must_use]
    pub fn prompt_state(&self) -> PromptState {
        self.sync().prompt()
    }

    /// Why the shell is not in the folder the panel last sent it to; `None` when it is (or was
    /// never sent anywhere).
    #[must_use]
    pub fn follow_status(&self) -> Option<FollowStatus> {
        self.sync().status()
    }
}

#[cfg(test)]
#[path = "cwd_sync_tests.rs"]
mod tests;
