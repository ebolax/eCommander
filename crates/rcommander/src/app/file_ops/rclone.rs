//! Review exactly the entries and filters that will be handed to the queue.

use super::{Dialog, FileOpsMsg, FollowUp, Submitted};
use crate::{
    app::{App, Effect, Message},
    i18n::{error_text, t},
    theme::{self, Tokens, fit, focus, layout},
};
use iced::{
    Element, Length,
    widget::{column, container, row, scrollable, text::Wrapping, text_editor},
};
use rc_engine::{AT_ONCE, Engine, FileDialog, PanelId, QueueListId, RclonePlan};

/// Build the display list once, including for large selections redrawn while scrolling.
#[derive(Debug, Clone)]
pub(super) struct Review {
    plan: Box<RclonePlan>,
    names: String,
    filters: text_editor::Content,
}

// Cursor and scroll position do not change the reviewed job.
impl PartialEq for Review {
    fn eq(&self, other: &Self) -> bool {
        self.plan == other.plan
            && self.names == other.names
            && self.filters.text() == other.filters.text()
    }
}
impl Eq for Review {}

#[derive(Debug, Clone)]
pub enum Filters {
    Edit(text_editor::Action),
    Reset,
    Clear,
}

pub(super) fn edit_filters(dialog: &mut Dialog, edit: Filters) {
    let Some(review) = &mut dialog.rclone else {
        return;
    };
    match edit {
        Filters::Edit(action) => {
            let changed = action.is_edit();
            review.filters.perform(action);
            if !changed {
                return;
            }
        }
        Filters::Reset => {
            review.filters = text_editor::Content::with_text(&review.plan.spec().excludes)
        }
        Filters::Clear => review.filters = text_editor::Content::new(),
    }
    dialog.error = None;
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
        let filters = text_editor::Content::with_text(&plan.spec().excludes);
        Self {
            plan,
            names,
            filters,
        }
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
        let Some(dialog) = self.file_ops.dialog.as_mut() else {
            return Vec::new();
        };
        let Some(review) = dialog.rclone.as_mut() else {
            return Vec::new();
        };
        if review.plan.set_excludes(&review.filters.text()).is_err() {
            dialog.error = Some("rclone_invalid_exclusions");
            return Vec::new();
        }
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
    let label = t!("setting.rclone.excludes");
    let change = |edit| super::wrap(FileOpsMsg::RcloneFilters(edit));
    let editor = text_editor(&review.filters)
        .id("ecommander.rclone.exclusions")
        .placeholder(t!("rclone.no_exclusions"))
        .font(theme::MONO_FONT)
        .size(theme::TEXT_SIZE)
        .height(132)
        .wrapping(Wrapping::Glyph)
        .on_action(move |action| change(Filters::Edit(action)))
        .style(move |_, status| text_editor::Style {
            background: tokens.surface.into(),
            border: iced::Border {
                color: if matches!(status, text_editor::Status::Focused { .. }) {
                    tokens.accent
                } else {
                    tokens.stroke
                },
                width: 1.0,
                radius: 4.0.into(),
            },
            value: tokens.text,
            placeholder: tokens.text_secondary,
            selection: iced::Color {
                a: 0.35,
                ..tokens.accent
            },
        });
    let filters = column![
        fit::line(label).font(theme::UI_FONT_STRONG),
        focus::Stop::field(editor, label),
    ]
    .spacing(5)
    .width(Length::Fill);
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
            filters
        ]
        .spacing(12),
        row![
            iced::widget::Space::new().width(Length::Fill),
            layout::secondary_button(t!("rclone.reset_exclusions"), Some(change(Filters::Reset))),
            layout::secondary_button(t!("rclone.clear_exclusions"), Some(change(Filters::Clear))),
        ]
        .spacing(8),
        fit::prose(t!("rclone.exclusions_help")).color(tokens.text_secondary),
        fit::prose(t!("rclone.delete_warning")).color(tokens.status.danger)
    ]
    .spacing(8)
    .into()
}

#[cfg(test)]
#[path = "rclone_tests.rs"]
mod tests;
