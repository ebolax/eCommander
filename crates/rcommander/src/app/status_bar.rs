//! The status bar at the window's bottom (under the function-key bar of `file_ops/fkey_bar.rs`),
//! which tells whether an update is there (RC-100-05), and how many port forwards run
//! (RC-110-03, `ssh.forwards_in_status_bar`) and how many server files are being edited through
//! copies (RC-110-01), a click away from their list.
//! The ways into the connection manager, the database dialog and the settings are in the menu
//! bar (RC-080-18).

use iced::{
    Element,
    widget::{Space, row, text},
};

use super::{App, Message, panel::Pane};
use crate::{
    i18n::t,
    theme::{
        self, Tokens,
        fit::{self, label_or_glyph},
    },
};
use std::time::{Duration, Instant};

const INFO_DURATION: Duration = Duration::from_secs(5);

/// The deadline also identifies the subscription. Two messages can arrive
/// during the same clock tick, so their expiry events must still be distinct.
fn next_deadline(now: Instant, previous: Option<Instant>) -> Instant {
    let deadline = now + INFO_DURATION;
    match previous {
        Some(old) if old >= deadline => old + Duration::from_nanos(1),
        _ => deadline,
    }
}

impl Pane {
    pub(super) fn show_error(&mut self, text: String) {
        self.error = Some(text);
        self.error_deadline = Some(next_deadline(Instant::now(), self.error_deadline));
    }
}

impl App {
    pub(super) fn expire_panel_error(&mut self, panel: rc_engine::PanelId, deadline: Instant) {
        let pane = self.pane_mut(panel);
        if pane.error_deadline == Some(deadline) {
            pane.error = None;
            pane.error_deadline = None;
        }
    }

    pub(super) fn panel_error_subscription(&self) -> iced::Subscription<Message> {
        iced::Subscription::batch(rc_engine::PanelId::BOTH.into_iter().filter_map(|panel| {
            let deadline = self.pane(panel).error_deadline?;
            Some(iced::Subscription::run_with(
                (panel, deadline),
                |&(panel, deadline)| {
                    iced::futures::stream::once(async move {
                        tokio::time::sleep_until(deadline.into()).await;
                        Message::PanelErrorExpired(panel, deadline)
                    })
                },
            ))
        }))
    }

    pub(super) fn show_info(&mut self, text: String) {
        self.info = Some(text);
        self.info_deadline = Some(next_deadline(Instant::now(), self.info_deadline));
    }

    pub(super) fn expire_info(&mut self, deadline: Instant) {
        // A queued timeout for an older message must not clear its replacement.
        if self.info_deadline == Some(deadline) {
            self.info = None;
            self.info_deadline = None;
        }
    }

    pub(super) fn info_subscription(&self) -> iced::Subscription<Message> {
        let Some(deadline) = self.info_deadline else {
            return iced::Subscription::none();
        };
        iced::Subscription::run_with(deadline, |deadline| {
            let deadline = *deadline;
            iced::futures::stream::once(async move {
                tokio::time::sleep_until(deadline.into()).await;
                Message::InfoExpired(deadline)
            })
        })
    }
}

#[cfg(test)]
#[path = "status_bar_tests.rs"]
mod tests;

/// One quiet line: a start-up notice (or else the latest news) on the left, cut at its end with
/// the whole text in a tooltip when it does not fit; port forwards and server-file edits on the
/// right, always whole.
pub(super) fn status_bar<'a>(app: &'a App, tokens: &'static Tokens) -> Element<'a, Message> {
    let (left, color) = match (&app.notice, &app.info) {
        (Some(notice), _) => (notice.as_str(), theme::iced_theme(tokens).palette().danger),
        (None, Some(info)) => (info.as_str(), tokens.text_secondary),
        (None, None) => ("", tokens.text_secondary),
    };
    row![
        // Cut at its end in the room the parts on the right leave (RC-110-17).
        fit::status_message(left, theme::STATUS_SIZE, color, tokens),
        forwards(app, tokens),
        super::quit::remote_edit::status(app, tokens),
    ]
    .spacing(16)
    .padding([0, 4])
    .into()
}

/// "Forwards: 2" while port forwards run, each in the tooltip as `127.0.0.1:5432 -> db:5432
/// (name)`; nothing while none runs or the setting hides it. Read from the engine each frame: a
/// lock and the few running ones.
fn forwards<'a>(app: &App, tokens: &'static Tokens) -> Element<'a, Message> {
    let running = app.engine.status_bar_forwards();
    if running.is_empty() {
        return Space::new().into();
    }
    let lines: Vec<String> = running
        .iter()
        .map(|forward| match &forward.name {
            Some(name) => format!("{} ({name})", forward.label()),
            None => forward.label(),
        })
        .collect();
    let face = label_or_glyph(t!("status.forwards", count = running.len()))
        .size(theme::STATUS_SIZE)
        .color(tokens.text_secondary)
        .wrapping(text::Wrapping::None);
    fit::tip(face, lines.join(", "), tokens)
}
