//! The background bar above the function keys lists jobs in queue order, excluding jobs
//! with a progress window. Each row has its own progress and controls. The summary stays
//! visible when collapsed or scrolling beyond `queue.strip_rows`.

use iced::{
    Alignment, Element, Length, Task,
    widget::{Column, Space, container, mouse_area, progress_bar, row, scrollable},
};
use rc_engine::{
    Command, JobId, JobState, QueueEntry,
    settings::{
        DEVICE_TRANSFER_HINT_KEY, ESCAPE_CANCEL_COPY_KEY, FKEY_BAR_KEY, HIDE_SINGLE_LANE_KEY,
        MKDIR_PREFILL_KEY, PROPERTIES_AUTO_COUNT_KEY, QUEUE_SOUND_KEY, RENAME_SELECTION_DIALOG_KEY,
        SHOW_AT_ONCE_KEY, STRIP_ROWS_KEY, TOTAL_SPEED_KEY, stored_bool, stored_setting,
    },
};

use super::{
    FileOpsMsg,
    jobs::{self, Totals, share_of},
    view::{action, kind_title},
    wrap,
};
use crate::{
    app::{App, Effect, Message},
    i18n::t,
    theme::{self, Tokens, fit},
};

/// How many jobs the bar lists while the setting is not read.
pub const DEFAULT_ROWS: usize = 5;

#[cfg(test)]
#[path = "strip_tests.rs"]
mod tests;

/// Use the already-updated queue snapshots; rendering never polls the filesystem or queue.
fn background_progress(jobs: &[&QueueEntry]) -> (f32, String) {
    let mut totals = Totals::default();
    for entry in jobs {
        totals.add(&entry.job);
    }
    let share = totals.share();
    let percent = crate::format::percent(share);
    let label = if totals.is_estimate() {
        format!("~{percent}")
    } else {
        percent
    };
    (share, label)
}

/// The settings the file operations read, as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stored {
    /// `appearance.function_key_bar`: the function-key bar shows.
    pub bar: bool,
    /// `mkdir.prefill_cursor_name`: F7 offers the name under the cursor.
    pub prefill: bool,
    /// `queue.strip_rows`.
    pub rows: usize,
    /// `queue.show_at_once`: the queue window lists the jobs run at once.
    pub at_once: bool,
    pub escape_cancel_copy: bool,
    pub auto_count_sizes: bool,
    pub queue_sound: bool,
    /// `queue.total_speed`: the queue window shows its running jobs' speed together.
    pub total_speed: bool,
    /// `queue.hide_single_lane`: the queue window leaves out a lane column all its jobs share.
    pub hide_single_lane: bool,
    /// `rename.selection_dialog`: Shift+F6 on several selected entries opens a dialog with a
    /// mask (RC-110-04).
    pub selection_dialog: bool,
    /// `panels.device_transfer_hint`: a panel on a device says that a transfer onto it runs
    /// (RC-110-16).
    pub device_hint: bool,
}

impl Default for Stored {
    fn default() -> Self {
        Self {
            bar: true,
            prefill: true,
            rows: DEFAULT_ROWS,
            at_once: true,
            escape_cancel_copy: false,
            auto_count_sizes: true,
            queue_sound: true,
            total_speed: true,
            hide_single_lane: true,
            selection_dialog: true,
            device_hint: true,
        }
    }
}

/// Whether the setting `key` is one of [`Stored`]'s.
pub fn concerns(key: &str) -> bool {
    [
        FKEY_BAR_KEY,
        MKDIR_PREFILL_KEY,
        STRIP_ROWS_KEY,
        SHOW_AT_ONCE_KEY,
        ESCAPE_CANCEL_COPY_KEY,
        PROPERTIES_AUTO_COUNT_KEY,
        QUEUE_SOUND_KEY,
        TOTAL_SPEED_KEY,
        HIDE_SINGLE_LANE_KEY,
        RENAME_SELECTION_DIALOG_KEY,
        DEVICE_TRANSFER_HINT_KEY,
    ]
    .contains(&key)
}

/// Every job of the bar at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum All {
    Pause,
    Resume,
    Cancel,
}

impl App {
    /// A progress window represents the entire batch, even while it displays just one file.
    /// Exclude all its jobs from both the bar and the background controls.
    pub(super) fn background(&self) -> Vec<&QueueEntry> {
        self.file_ops
            .bar
            .iter()
            .filter(|entry| {
                !self.file_ops.jobs.foreground_jobs().any(|job| {
                    job.id() == entry.job.id
                        || (entry.job.batch.is_some() && job.snapshot.batch == entry.job.batch)
                })
            })
            .collect()
    }

    /// A job's progress: its row in the bar and in the open queue window take the queue's state
    /// and progress of it - one row patched, no copy of the whole queue nor of the job's
    /// sources and failures (RC-080-45).
    pub(super) fn progress_rows(&mut self, job: JobId) {
        let in_bar = self.file_ops.bar.iter_mut().find(|e| e.job.id == job);
        let in_window = self
            .queue_window
            .as_mut()
            .and_then(|window| window.entries.iter_mut().find(|e| e.job.id == job));
        if in_bar.is_none() && in_window.is_none() {
            return;
        }
        let Ok((state, progress)) = self.engine.ops().job_progress(job) else {
            return;
        };
        // The final progress event can already see a terminal state. The lightweight
        // snapshot lacks skips and failures, so reapply the queue's visibility rules
        // before drawing this row, even if Finished has not reached the UI yet.
        if state.is_finished() {
            self.refresh_queue_window();
            return;
        }
        for entry in in_bar.into_iter().chain(in_window) {
            entry.job.state = state;
            entry.job.progress = progress.clone();
        }
    }

    /// Pause all, Resume all or Cancel all: every job of the bar, the last first, so a job
    /// behind one that stops does not start in between.
    pub(super) fn steer_background(&self, all: All) -> Vec<Effect> {
        let commands: Vec<Command> = self
            .background()
            .into_iter()
            .filter(|entry| {
                let paused = entry.job.state == JobState::Paused;
                match all {
                    All::Pause => !paused,
                    All::Resume => paused,
                    All::Cancel => true,
                }
            })
            .map(|entry| entry.job.id)
            .rev()
            .map(|job| match all {
                All::Pause => Command::OpsPause { job },
                All::Resume => Command::OpsResume { job },
                All::Cancel => Command::OpsCancel { job },
            })
            .collect();
        if commands.is_empty() {
            return Vec::new();
        }
        vec![Effect::Dispatch(self.active, commands)]
    }

    pub(super) fn apply_file_ops_settings(&mut self, settings: Stored) {
        self.file_ops.escape_cancel_copy = settings.escape_cancel_copy;
        self.file_ops.manual_properties_count = !settings.auto_count_sizes;
        self.file_ops.hide_bar = !settings.bar;
        self.file_ops.mkdir_blank = !settings.prefill;
        self.file_ops.rename_inline = !settings.selection_dialog;
        self.file_ops.strip_rows = Some(settings.rows);
        self.file_ops.hide_at_once = !settings.at_once;
        self.file_ops.queue_alert.muted = !settings.queue_sound;
        self.file_ops.hide_total_speed = !settings.total_speed;
        self.file_ops.hide_single_lane = settings.hide_single_lane;
        self.file_ops.hide_device_hint = !settings.device_hint;
        self.show_device_hints();
        self.refresh_queue_window();
    }

    /// Reads the function-key bar, whether F7 offers the name under the cursor, how many jobs
    /// the background bar lists, whether the queue window lists the jobs run at once, whether it
    /// shows their speed together, whether it leaves out a lane column all its jobs share,
    /// whether Shift+F6 on several entries opens a dialog and whether a panel on a device says
    /// that a transfer onto it runs.
    pub(in crate::app) fn file_ops_settings_task(&self) -> Task<Message> {
        let Some(db) = self.db.clone() else {
            return Task::none();
        };
        Task::perform(
            async move {
                // What is not stored keeps the default (RC-080-53: one place for it).
                let mut stored = Stored::default();
                let switches = [
                    (&mut stored.bar, FKEY_BAR_KEY),
                    (&mut stored.prefill, MKDIR_PREFILL_KEY),
                    (&mut stored.escape_cancel_copy, ESCAPE_CANCEL_COPY_KEY),
                    (&mut stored.at_once, SHOW_AT_ONCE_KEY),
                    (&mut stored.auto_count_sizes, PROPERTIES_AUTO_COUNT_KEY),
                    (&mut stored.queue_sound, QUEUE_SOUND_KEY),
                    (&mut stored.total_speed, TOTAL_SPEED_KEY),
                    (&mut stored.hide_single_lane, HIDE_SINGLE_LANE_KEY),
                    (&mut stored.selection_dialog, RENAME_SELECTION_DIALOG_KEY),
                    (&mut stored.device_hint, DEVICE_TRANSFER_HINT_KEY),
                ];
                for (value, key) in switches {
                    *value = stored_bool(&db, key).await;
                }
                if let Some(rows) = stored_setting(&db, STRIP_ROWS_KEY)
                    .await
                    .and_then(|value| value.as_u64())
                    .and_then(|rows| usize::try_from(rows).ok())
                {
                    stored.rows = rows;
                }
                stored
            },
            |stored| wrap(FileOpsMsg::Settings(stored)),
        )
    }
}

const JOB_ROW_HEIGHT: f32 = 28.0;

pub(super) struct Look<'a> {
    pub expanded: bool,
    pub rows: usize,
    pub tracked: &'a jobs::Jobs,
}

pub(super) fn background_bar<'a>(
    jobs: &[&'a QueueEntry],
    look: &Look<'_>,
    tokens: &'static Tokens,
) -> Element<'a, Message> {
    let (share, percent) = background_progress(jobs);
    let marker = if look.expanded {
        "\u{25be}"
    } else {
        "\u{25b8}"
    };
    let header = mouse_area(
        row![
            fit::line(marker).color(tokens.accent),
            fit::line(t!("ops.background", count = jobs.len())).color(tokens.text_secondary),
            progress_bar(0.0..=1.0, share)
                .length(160)
                .girth(6)
                .style(theme::progress),
            fit::line(percent).color(tokens.text_secondary),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .on_press(wrap(FileOpsMsg::Expand(!look.expanded)));
    let pause = if jobs.iter().all(|entry| entry.job.state == JobState::Paused) {
        action(t!("ops.resume_all"), FileOpsMsg::All(All::Resume), tokens)
    } else {
        action(t!("ops.pause_all"), FileOpsMsg::All(All::Pause), tokens)
    };
    let mut header = row![header, Space::new().width(Length::Fill), pause];
    header = header.push(action(
        t!("ops.cancel_all"),
        FileOpsMsg::All(All::Cancel),
        tokens,
    ));
    // The queue window, with every job and its order (RC-010-14).
    let queue = action(
        t!("ops.queue_window"),
        FileOpsMsg::Key(Box::new(Command::QueueWindow {})),
        tokens,
    );
    let header = header.push(queue).spacing(8).align_y(Alignment::Center);
    let mut lines = Column::new().spacing(4).push(header);
    if look.expanded {
        const GAP: f32 = 4.0;
        let rows = Column::with_children(jobs.iter().map(|entry| {
            // Jobs owned by an agent have no progress window in this application.
            background_row(entry, look.tracked.get(entry.job.id).is_some(), tokens)
        }))
        .spacing(GAP);
        let visible = look.rows.max(1);
        lines = if jobs.len() > visible {
            let height = (JOB_ROW_HEIGHT + GAP) * visible as f32 - GAP;
            lines.push(scrollable(rows.padding(iced::Padding::ZERO.right(14))).height(height))
        } else {
            lines.push(rows)
        };
    }
    container(lines)
        .padding([4, 12])
        .width(Length::Fill)
        .style(move |_| theme::panel(tokens, false))
        .into()
}

fn background_row<'a>(
    entry: &'a QueueEntry,
    can_show: bool,
    tokens: &'static Tokens,
) -> Element<'a, Message> {
    let job = &entry.job;
    let id = job.id;
    let what = jobs::sources_of(&job.kind)
        .first()
        .and_then(|source| source.path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let pause = if job.state == JobState::Paused {
        action(t!("ops.resume"), FileOpsMsg::Resume(id), tokens)
    } else {
        action(t!("ops.pause"), FileOpsMsg::Pause(id), tokens)
    };
    let share = share_of(job);
    let controls = row![
        fit::line(kind_title(&job.kind)),
        fit::path_line(what, tokens.text_secondary, tokens),
        progress_bar(0.0..=1.0, share)
            .length(160)
            .girth(6)
            .style(theme::progress),
        fit::line(crate::format::percent(share)),
        pause,
        action(t!("ops.cancel"), FileOpsMsg::Abort(id), tokens),
    ];
    let controls = if can_show {
        controls.push(action(t!("ops.show"), FileOpsMsg::Foreground(id), tokens))
    } else {
        controls
    };
    controls
        .height(JOB_ROW_HEIGHT)
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}
