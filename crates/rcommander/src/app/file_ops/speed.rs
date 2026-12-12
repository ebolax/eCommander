//! A progress window owns its draft across files. Until Apply, the old rate stays active.
use std::num::NonZeroU32;

use iced::{
    Alignment, Element,
    widget::{row, text_input},
};
use rc_engine::{JobId, JobKind};

use super::{App, FileOpsMsg, Message, jobs::Tracked, wrap};
use crate::{
    i18n::t,
    theme::{self, Tokens, fit, layout},
};

pub(super) fn draft(limit: Option<NonZeroU32>) -> String {
    limit.map(|n| n.to_string()).unwrap_or_default()
}

pub(super) fn parse(value: &str) -> Result<Option<NonZeroU32>, &'static str> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.len() > 7 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid_speed_limit");
    }
    value.parse().map(Some).map_err(|_| "invalid_speed_limit")
}

impl Tracked {
    pub(in crate::app) fn is_copy(&self) -> bool {
        matches!(
            self.snapshot.kind,
            JobKind::Copy { .. } | JobKind::CopyAs { .. }
        )
    }
}

pub(super) fn field<'a>(job: &'a Tracked, tokens: &'static Tokens) -> Element<'a, Message> {
    let id = job.progress_id;
    let active = job.snapshot.options.speed_limit_kbps;
    let value = parse(&job.speed_draft);
    let apply = wrap(FileOpsMsg::ApplySpeed(id));
    // field-label: ops.speed_limit is the caption beside the editor.
    let input = text_input(t!("ops.unlimited"), &job.speed_draft)
        .id(iced::widget::Id::from(format!("file_ops.speed.{id}")))
        .style(theme::text_field)
        .on_input(move |text| wrap(FileOpsMsg::EditSpeed(id, text)))
        .on_submit(apply.clone())
        .font(theme::UI_FONT)
        .size(theme::TEXT_SIZE)
        .padding([5, 7])
        .width(104);
    let mut fields = row![
        layout::caption(t!("ops.speed_limit"), Some(tokens.text_secondary)),
        input,
        layout::secondary_button(
            t!("settings.apply"),
            value.is_ok_and(|v| v != active).then_some(apply)
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if value.is_err() {
        fields = fields.push(fit::line(t!("ops.speed_range")).color(tokens.status.danger));
    } else if value != Ok(active) {
        let current =
            active.map_or_else(|| t!("ops.unlimited").to_owned(), |n| format!("{n} KB/s"));
        fields = fields
            .push(fit::line(t!("ops.active_speed", speed = current)).color(tokens.text_secondary));
    }
    fields.into()
}

impl App {
    pub(super) fn edit_speed(&mut self, progress_id: JobId, draft: Option<String>) {
        let jobs = &mut self.file_ops.jobs;
        let Some(job) = jobs.progress_job(progress_id).filter(|j| j.is_copy()) else {
            return;
        };
        let id = job.id();
        if let Some(text) = draft {
            if let Some(job) = jobs.get_mut(id) {
                job.speed_draft = text;
            }
            return;
        }
        let Ok(limit) = parse(&job.speed_draft) else {
            return;
        };
        // A completion event can be in flight as the window advances to its next source.
        if jobs
            .siblings(id)
            .into_iter()
            .any(|job| matches!(self.engine.ops().set_copy_speed_limit(job, limit), Ok(true)))
        {
            jobs.speed_applied(id, limit);
        }
    }
}
