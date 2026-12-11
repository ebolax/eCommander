//! rclone statistics use dynamically discovered per-item totals, not a pre-counted copy plan.

use super::{FileOpsMsg, jobs::Tracked, question::Card, wrap};
use crate::{
    format,
    i18n::t,
    theme::{self, Tokens, fit, icon::Icon, layout},
};
use iced::{
    Length,
    widget::{column, progress_bar, row},
};

pub(super) fn card<'a>(job: &'a Tracked, tokens: &'static Tokens) -> Card<'a> {
    let progress = &job.snapshot.progress;
    let status = progress.rclone.as_ref().expect("rclone progress");
    let phase = if job.paused() {
        t!("ops.paused")
    } else if progress.waiting_for_target.is_some() {
        t!("ops.waiting_target")
    } else {
        match status.phase.as_str() {
            "syncing" => t!("rclone.syncing"),
            "finishing" => t!("rclone.finishing"),
            _ => t!("rclone.scanning"),
        }
    };
    let share = if status.total_bytes > 0 {
        (status.bytes as f64 / status.total_bytes as f64).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let item = t!("rclone.item", index = status.index, total = status.count);
    let figures = t!(
        "rclone.bytes",
        done = format::size(status.bytes),
        total = format::size(status.total_bytes)
    );
    let stats = t!(
        "rclone.stats",
        checks = format::count(status.checks),
        deleted = format::count(status.deletes),
        errors = format::count(status.errors)
    );
    let entry = t!("rclone.entry", name = &status.entry_name);
    let copies = t!(
        "rclone.copies",
        done = format::count(status.transfers),
        total = format::count(status.total_transfers)
    );
    let current = progress
        .current
        .as_ref()
        .map(|path| path.path.display().to_string())
        .unwrap_or_default();
    let pause = if job.paused() {
        layout::secondary_icon_button(
            Icon::Resume,
            t!("ops.progress_resume"),
            Some(wrap(FileOpsMsg::Resume(job.id()))),
        )
    } else {
        layout::secondary_icon_button(
            Icon::Pause,
            t!("ops.progress_pause"),
            Some(wrap(FileOpsMsg::Pause(job.id()))),
        )
    };
    let buttons = layout::button_row(
        None,
        [
            pause,
            layout::secondary_icon_button(
                Icon::Background,
                t!("ops.to_background"),
                Some(wrap(FileOpsMsg::Background(job.id()))),
            ),
            layout::secondary_icon_button(
                Icon::Close,
                t!("ops.cancel"),
                Some(wrap(FileOpsMsg::Abort(job.id()))),
            ),
        ],
        [],
    );
    let body = column![
        fit::line(phase),
        fit::path_line(entry, tokens.text, tokens),
        fit::path_line(current, tokens.text_secondary, tokens),
        row![fit::line(item).width(Length::Fill), fit::line(copies)].spacing(12),
        progress_bar(0.0..=1.0, share)
            .girth(8)
            .style(theme::progress),
        row![
            fit::line(figures).width(Length::Fill),
            fit::line(stats).color(tokens.text_secondary)
        ]
        .spacing(12),
        fit::line(t!(
            "rclone.rate",
            speed = format::size(status.bytes_per_second),
            elapsed = super::view::duration(status.elapsed_seconds)
        ))
        .color(tokens.text_secondary),
        buttons,
    ]
    .spacing(6);
    (
        fit::line(t!("rclone.title"))
            .font(theme::UI_FONT_STRONG)
            .into(),
        body.into(),
    )
}

#[cfg(test)]
#[path = "rclone_view_tests.rs"]
mod tests;
