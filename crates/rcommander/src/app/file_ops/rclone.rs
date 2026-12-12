//! Review exactly the entries and filters that will be handed to the queue.

use super::{Dialog, FileOpsMsg, FollowUp, Submitted};
use crate::{
    app::{App, Effect, Message},
    i18n::{error_text, t},
    theme::{self, Tokens, fit},
};
use iced::{
    Element, Length,
    widget::{column, container, row, scrollable, text::Wrapping},
};
use rc_engine::{AT_ONCE, Engine, FileDialog, PanelId, QueueListId, RclonePlan};

/// Build the display list once, including for large selections redrawn while scrolling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Review {
    plan: Box<RclonePlan>,
    names: String,
}

impl Review {
    fn new(plan: Box<RclonePlan>) -> Self {
        let mut names = String::new();
        for source in &plan.spec().sources {
            let Some(name) = source.path.file_name() else {
                continue;
            };
            if !names.is_empty() {
                names.push('\n');
            }
            for ch in name.to_string_lossy().chars() {
                match ch {
                    '\n' => names.push_str("\\n"),
                    '\r' => names.push_str("\\r"),
                    _ => names.push(ch),
                }
            }
        }
        Self { plan, names }
    }
}

#[derive(Debug, Clone)]
pub enum Call {
    Prepare(PanelId),
    Start(PanelId, Box<RclonePlan>, Option<QueueListId>),
}

impl Call {
    pub async fn run(self, engine: Engine) -> FileOpsMsg {
        match self {
            Self::Prepare(panel) => FileOpsMsg::RcloneReady(
                panel,
                engine
                    .prepare_rclone(panel)
                    .await
                    .map(Box::new)
                    .map_err(|e| e.code()),
            ),
            Self::Start(panel, plan, queue) => {
                let result = engine
                    .submit_rclone(*plan, queue.unwrap_or(AT_ONCE))
                    .await
                    .map(|job| vec![job])
                    .map_err(|e| e.code());
                FileOpsMsg::Submitted(Box::new(Submitted {
                    panel,
                    follow: FollowUp::Refresh,
                    background: queue.is_some(),
                    result,
                    detail: None,
                    refused: None,
                    asked: None,
                }))
            }
        }
    }
}

impl App {
    pub(in crate::app) fn review_rclone(&self, panel: PanelId) -> Vec<Effect> {
        if self.file_ops_blocks_panel() {
            return Vec::new();
        }
        vec![Effect::Rclone(Call::Prepare(panel))]
    }

    pub(super) fn rclone_ready(
        &mut self,
        panel: PanelId,
        result: Result<Box<RclonePlan>, &'static str>,
    ) -> Vec<Effect> {
        match result {
            Err(code) => self.pane_mut(panel).show_error(error_text(code)),
            Ok(plan) if !self.file_ops_blocks_panel() && !self.dialog_open() => {
                let pane = self.pane(panel);
                if pane.on_parent() && pane.state.selection.is_empty() {
                    return Vec::new();
                }
                let mut dialog = Dialog::new(panel, FileDialog::RcloneSync);
                dialog.count = plan.spec().sources.len();
                dialog.rclone = Some(Review::new(plan));
                dialog.offer_lists(self.engine.ops().lists(), self.file_ops.queue_target);
                self.file_ops.dialog = Some(dialog);
            }
            Ok(_) => {}
        }
        Vec::new()
    }

    pub(super) fn start_rclone(&mut self, background: bool) -> Vec<Effect> {
        let Some(dialog) = self.file_ops.dialog.take() else {
            return Vec::new();
        };
        let Some(Review { plan, .. }) = dialog.rclone else {
            return Vec::new();
        };
        let queue = background.then(|| {
            self.file_ops.queue_target = dialog.queue;
            dialog.queue
        });
        vec![Effect::Rclone(Call::Start(dialog.panel, plan, queue))]
    }
}

pub(super) fn details<'a>(review: &'a Review, tokens: &'static Tokens) -> Element<'a, Message> {
    let spec = review.plan.spec();
    let path = |label: &'static str, value: &std::path::Path| {
        row![
            fit::line(label).width(96).color(tokens.text_secondary),
            fit::prose(value.display().to_string()).wrapping(Wrapping::WordOrGlyph)
        ]
        .spacing(8)
    };
    let excludes = if spec.excludes.is_empty() {
        t!("rclone.no_exclusions")
    } else {
        &spec.excludes
    };
    let list = |label: String, content: &'a str| {
        column![
            fit::line(label).font(theme::UI_FONT_STRONG),
            container(
                scrollable(
                    container(fit::prose(content).wrapping(Wrapping::WordOrGlyph)).padding([0, 10])
                )
                .height(116)
                .width(Length::Fill)
            )
            .padding([8, 0])
            .style(move |_| theme::panel(tokens, false))
        ]
        .spacing(5)
        .width(Length::Fill)
    };
    column![
        path(t!("rclone.source"), &spec.root.path),
        path(t!("rclone.destination"), &spec.target.path),
        row![
            list(
                t!("rclone.selected", total = spec.sources.len()),
                &review.names
            ),
            list(t!("setting.rclone.excludes").to_owned(), excludes)
        ]
        .spacing(12),
        fit::prose(t!("rclone.delete_warning")).color(tokens.status.danger)
    ]
    .spacing(8)
    .into()
}

#[cfg(test)]
#[path = "rclone_tests.rs"]
mod tests;
