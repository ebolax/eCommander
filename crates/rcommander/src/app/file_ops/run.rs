//! A job's way through the window: adopted when the engine took it, moved on by the queue's
//! events, answered by itself where "skip all" was chosen, and when it is over affected panels read
//! again, the copied sources deselected, the cursor on what was made or renamed. A move's
//! sources are deselected when it starts: they leave the panel anyway (owner, 2026-10-19). A
//! panel on a portable device that another job still writes to is left as it is until that job
//! is over (`device_hint.rs`, RC-110-16).

use std::collections::HashMap;

use rc_engine::{
    Answer, Command, ErrorChoice, Failure, JobChange, JobId, JobKind, JobState, PanelId, Question,
};

use super::{
    FollowUp, Submit, Submitted,
    dialog::cursor_on,
    jobs::{self, Tracked},
};
use crate::{
    app::{App, Effect, cert_trust::Again},
    i18n::{error_text, t},
};

/// Commands following a finished operation. Only place the cursor on a created name
/// when the operation succeeded and the panel can show it.
pub fn follow_commands(panel: PanelId, follow: &FollowUp, place_cursor: bool) -> Vec<Command> {
    let refresh = |panel| Command::Refresh { panel: Some(panel) };
    match follow {
        FollowUp::Transfer { .. } | FollowUp::Refresh | FollowUp::StagedClipboard(_) => {
            vec![refresh(panel), refresh(panel.other())]
        }
        FollowUp::Delete => vec![refresh(panel)],
        FollowUp::Cursor(name) => {
            let mut commands = vec![refresh(panel)];
            if let (true, Some(name)) = (place_cursor, name) {
                commands.push(Command::SetCursor {
                    panel: Some(panel),
                    target: cursor_on(name),
                });
            }
            commands
        }
    }
}

impl App {
    /// Queue/strip Show raises this operation's window without hiding any other operation.
    pub(super) fn foreground_job(&mut self, job: JobId) -> Vec<Effect> {
        if self.file_ops.jobs.get(job).is_none() {
            return Vec::new();
        }
        self.file_ops.jobs.set_foreground(job, true);
        let Some(tracked) = self.file_ops.jobs.get(job) else {
            return Vec::new();
        };
        self.dialog_window_front(crate::app::dialog_windows::DialogWindow::Progress(
            tracked.progress_id,
        ))
    }

    pub(super) fn escape_progress(&mut self, id: JobId) -> Vec<Effect> {
        let Some(job) = self.file_ops.jobs.get_mut(id).filter(|job| job.foreground) else {
            return Vec::new();
        };
        if job.confirming_cancel || (self.file_ops.escape_cancel_copy && job.is_copy()) {
            job.confirming_cancel = !job.confirming_cancel;
            return Vec::new();
        }
        self.background_job(id)
    }

    // The current file may have finished while the user was deciding.
    pub(super) fn answer_cancel_copy(&mut self, progress: JobId, cancel: bool) -> Vec<Effect> {
        let Some(job) = self
            .file_ops
            .jobs
            .progress_job(progress)
            .filter(|job| job.confirming_cancel)
        else {
            return Vec::new();
        };
        let id = job.id();
        self.file_ops.jobs.get_mut(id).unwrap().confirming_cancel = false;
        if cancel {
            self.steer_all(id, |job| Command::OpsCancel { job })
        } else {
            Vec::new()
        }
    }

    /// Dismiss the progress window while its operation continues in the background.
    pub(super) fn background_job(&mut self, job: JobId) -> Vec<Effect> {
        if !self
            .file_ops
            .jobs
            .get(job)
            .is_some_and(|job| job.foreground)
        {
            return Vec::new();
        }
        self.file_ops.jobs.set_foreground(job, false);
        self.file_ops.collapsed = false;
        Vec::new()
    }

    /// The engine took a job, or the jobs of one operation (or refused it): the window follows
    /// each from the queue's own snapshot, which holds what the job did and asked before this
    /// message came. Of several, the first that has not finished goes into the progress window,
    /// the next ones follow it there (`jobs.rs`). One a locked vault refused goes to the unlock
    /// prompt, which submits it again once the vault is open; one a certificate or plain FTP
    /// question stopped waits for the answer, which submits it again (RC-110-37).
    pub(super) fn submitted(&mut self, submitted: Submitted) -> Vec<Effect> {
        let Submitted {
            panel,
            follow,
            background,
            result,
            detail,
            refused,
            asked,
        } = submitted;
        if let Some(command) = refused {
            return self.ops_refused(Submit {
                panel,
                command,
                follow,
                background,
            });
        }
        if let Some((question, command)) = asked {
            let submit = Submit {
                panel,
                command,
                follow,
                background,
            };
            return self.cert_refused(question, panel, Again::Ops(Box::new(submit)));
        }
        let snapshots = match result {
            Ok(snapshots) => snapshots,
            Err(code) => {
                self.pane_mut(panel)
                    .show_error(detail.unwrap_or_else(|| error_text(code)));
                return Vec::new();
            }
        };
        let show_queue = background
            && snapshots.iter().any(|job| {
                matches!(
                    job.kind,
                    JobKind::Copy { .. }
                        | JobKind::Move { .. }
                        | JobKind::Delete { .. }
                        | JobKind::RcloneSync { .. }
                )
            });
        let mut effects = Vec::new();
        if follow == (FollowUp::Transfer { deselect: false }) {
            let kinds = snapshots.iter().map(|snapshot| &snapshot.kind);
            let names = self.selected_sources(panel, kinds, &[]);
            if !names.is_empty() {
                let deselect = Command::ToggleSelection {
                    panel: Some(panel),
                    names,
                };
                effects.push(Effect::Dispatch(panel, vec![deselect]));
            }
        }
        let mut foreground = !background;
        let (mut adopted, mut finished) = (Vec::new(), Vec::new());
        // A job just adopted has been told no "skip all" yet: nothing to answer for it here.
        for snapshot in snapshots {
            let id = snapshot.id;
            let snapshot = self.engine.ops().job(id).unwrap_or(snapshot);
            let jobs = &mut self.file_ops.jobs;
            if let Some(done) = jobs.adopt_unmeasured(snapshot, panel, follow.clone(), foreground) {
                finished.push(done);
                continue;
            }
            if foreground {
                jobs.set_foreground(id, true);
                foreground = false;
            }
            adopted.push(id);
        }
        if background && !adopted.is_empty() {
            self.file_ops.collapsed = false;
        }
        // The pace once per operation, the panels read again once per batch (RC-080-45).
        self.file_ops.jobs.measure_adopted(&adopted);
        self.show_device_hints();
        let mut last_of: HashMap<u64, usize> = HashMap::new();
        for (at, done) in finished.iter().enumerate() {
            if let Some(batch) = done.snapshot.batch {
                last_of.insert(batch, at);
            }
        }
        for (at, done) in finished.into_iter().enumerate() {
            let later = done
                .snapshot
                .batch
                .is_some_and(|batch| last_of.get(&batch) != Some(&at));
            effects.extend(self.job_finished(done, later));
        }
        if show_queue {
            effects.extend(self.open_background_queue());
        }
        effects
    }

    /// Pauses, resumes or cancels job `job` - in the progress window its whole operation, every
    /// job of its batch (RC-010-14); the queue window steers each job on its own.
    pub(super) fn steer_all(&self, job: JobId, command: fn(JobId) -> Command) -> Vec<Effect> {
        let jobs = &self.file_ops.jobs;
        let Some(tracked) = jobs.get(job) else {
            return vec![Effect::Dispatch(self.active, vec![command(job)])];
        };
        let ids = if tracked.foreground {
            jobs.siblings(job)
        } else {
            vec![job]
        };
        vec![Effect::Dispatch(
            tracked.panel,
            ids.into_iter().map(command).collect(),
        )]
    }

    /// A change of a job the queue announced.
    pub(in crate::app) fn on_job(&mut self, job: JobId, change: JobChange) -> Vec<Effect> {
        match change {
            // Progress moves no job in the queue's order: the bar's and the window's row of the
            // job take its progress, the queue is not read again (RC-080-45).
            JobChange::Progress { .. } => self.progress_rows(job),
            _ => self.refresh_queue_for_change(Some((job, &change))),
        }
        let ended = self.file_ops.jobs.apply(job, change);
        // A panel on a device says what it takes, as far as it is; over, no longer (RC-110-16).
        self.show_device_hints();
        match ended {
            Some(mut done) => {
                // The events carry no failures: the queue's own snapshot of the ended job has
                // them, for the status line.
                if let Ok(snapshot) = self.engine.ops().job(job) {
                    done.snapshot = snapshot;
                }
                self.job_finished(done, false)
            }
            None => self.skip_if_asked(job),
        }
    }

    /// A failing file of a job that was told "skip all" is skipped without asking.
    pub(super) fn skip_if_asked(&self, job: JobId) -> Vec<Effect> {
        let Some(tracked) = self.file_ops.jobs.get(job) else {
            return Vec::new();
        };
        if !(tracked.skip_errors && matches!(tracked.snapshot.question, Some(Question::Error(_)))) {
            return Vec::new();
        }
        let answer = Answer::Error {
            choice: ErrorChoice::Skip,
        };
        vec![Effect::Dispatch(
            tracked.panel,
            vec![Command::OpsAnswer { job, answer }],
        )]
    }

    /// A job is over: what failed goes into the panel's status line, a copy's sources that made
    /// it are deselected, and once the last job of its batch is over - `later` when one more of
    /// it is still to be handled - affected panels are read again (RC-080-45: once per batch, not
    /// twice per job).
    fn job_finished(&mut self, done: Tracked, later: bool) -> Vec<Effect> {
        let panel = done.panel;
        let snapshot = &done.snapshot;
        let completed = snapshot.state == JobState::Completed;
        if completed
            && snapshot.failures.is_empty()
            && matches!(snapshot.kind, JobKind::RcloneSync { .. })
        {
            self.show_info(
                if snapshot
                    .progress
                    .rclone
                    .as_ref()
                    .is_some_and(|status| status.count == 0)
                {
                    t!("rclone.excluded_all").to_owned()
                } else {
                    t!("rclone.completed").to_owned()
                },
            );
        }
        if let Some(failure) = snapshot.failures.last() {
            self.pane_mut(panel).show_error(if completed {
                t!("ops.failed_files", count = snapshot.failures.len())
            } else {
                error_text(&failure.code)
            });
        }
        let mut commands = Vec::new();
        if let (true, FollowUp::Transfer { deselect: true }) = (completed, &done.follow) {
            let names = self.copied_names(&done);
            if !names.is_empty() {
                commands.push(Command::ToggleSelection {
                    panel: Some(panel),
                    names,
                });
            }
        }
        let batch_left = later || self.file_ops.jobs.batch_followed(snapshot.batch);
        if !batch_left {
            let clean = completed && snapshot.failures.is_empty();
            // Newly created names are not part of the fixed search result.
            let place_cursor = clean && !self.engine.panel(panel).is_feed();
            commands.extend(follow_commands(panel, &done.follow, place_cursor));
            if done.follow == (FollowUp::Transfer { deselect: true }) {
                commands.retain(|command| match command {
                    Command::Refresh { panel: Some(id) } => {
                        let shown = self.engine.panel(*id);
                        shown.flat.is_some() || copy_affects(&snapshot.kind, &shown.path)
                    }
                    _ => true,
                });
            }
            if done.follow == FollowUp::Delete {
                let source = self.engine.panel(panel);
                let other = self.engine.panel(panel.other());
                // Flat views may delete sources outside their displayed directory. Keep the
                // conservative refresh there; ordinary deletion cannot affect unrelated folders.
                let ordinary = matches!(&snapshot.kind, JobKind::Delete { sources, .. }
                    if sources.iter().all(|path| path.backend == source.path.backend
                        && path.path.parent() == Some(source.path.path.as_path())));
                if !ordinary
                    || source.flat.is_some()
                    || (source.path.backend == other.path.backend
                        && (other.flat.is_some() || other.path.path.starts_with(&source.path.path)))
                {
                    commands.push(Command::Refresh {
                        panel: Some(panel.other()),
                    });
                }
            }
        }
        // A device another job still writes to is read when that one is over (RC-110-16).
        commands.retain(|command| !self.waits_for_device(command));
        if commands.is_empty() {
            return Vec::new();
        }
        vec![Effect::Dispatch(panel, commands)]
    }

    /// The selected entries of the panel that a copy took and copied without a failure.
    fn copied_names(&self, done: &Tracked) -> Vec<String> {
        let snapshot = &done.snapshot;
        self.selected_sources(done.panel, [&snapshot.kind], &snapshot.failures)
    }

    /// The selected entries of `panel` among the sources of `kinds`, but those `failures` are
    /// in; the panel's state is read once for all of them.
    fn selected_sources<'a>(
        &self,
        panel: PanelId,
        kinds: impl IntoIterator<Item = &'a JobKind>,
        failures: &[Failure],
    ) -> Vec<String> {
        let state = self.engine.panel(panel);
        kinds
            .into_iter()
            .flat_map(jobs::sources_of)
            .filter(|source| source.backend == state.path.backend)
            .filter(|source| {
                !failures
                    .iter()
                    .any(|failure| failure.path.path.starts_with(&source.path))
            })
            .filter_map(|source| {
                if state.is_feed() {
                    let name = source.path.strip_prefix(&state.path.path).unwrap_or(&source.path);
                    Some(name.to_string_lossy().into_owned())
                } else if source.path.parent() == Some(state.path.path.as_path()) {
                    Some(source.path.file_name()?.to_string_lossy().into_owned())
                } else {
                    None
                }
            })
            .filter(|name| state.selection.contains(name))
            .collect()
    }
}

/// A copy changes its destination, including newly created ancestors, but not unrelated
/// source folders. Masked/batched copies share a destination directory.
fn copy_affects(kind: &JobKind, shown: &rc_engine::VfsPath) -> bool {
    let directory = match kind {
        JobKind::Copy { target, .. } => Some(target.clone()),
        JobKind::CopyAs { target, .. } => target.parent(),
        _ => return true,
    };
    directory.is_none_or(|directory| {
        shown.backend == directory.backend
            && (shown.path.starts_with(&directory.path) || directory.path.starts_with(&shown.path))
    })
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
