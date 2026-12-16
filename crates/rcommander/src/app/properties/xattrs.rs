//! Read local metadata independently of the editable permissions and timestamp form.
use super::{Effect, Message, PropsMsg};
use crate::{
    i18n::t,
    recover::LogPanic as _,
    theme::{Tokens, fit::prose, icon::Icon, layout},
};
use iced::{
    Element, Task,
    widget::{column, row, scrollable, text},
};
use rc_engine::{EntryKind, PropertiesReport};
use rc_vfs::{BackendId, xattrs::Snapshot};
use std::{io, path::PathBuf, sync::Arc};

#[derive(Debug, Clone)]
pub enum Action {
    Open,
    Back,
    Ask(usize),
    Cancel,
    Delete(usize),
    Finished(Arc<()>, Result<Arc<Snapshot>, String>),
}

#[derive(Debug)]
pub(super) struct Section {
    pub(super) visible: bool,
    path: PathBuf,
    request: Arc<()>,
    snapshot: Option<Arc<Snapshot>>,
    pending: Option<usize>,
    busy: bool,
    error: Option<String>,
}

fn message(action: Action) -> Message {
    Message::Properties(PropsMsg::Xattrs(action))
}

impl Section {
    pub(super) fn new(report: &PropertiesReport) -> Option<Self> {
        let [item] = report.items.as_slice() else {
            return None;
        };
        if item.path.backend != BackendId::Local
            || !matches!(item.entry.kind, EntryKind::File | EntryKind::Dir)
        {
            return None;
        }
        Some(Self {
            visible: false,
            path: item.path.path.clone(),
            request: Arc::new(()),
            snapshot: None,
            pending: None,
            busy: false,
            error: None,
        })
    }

    fn run(&mut self, remove: Option<(Arc<Snapshot>, usize)>) -> Effect {
        self.busy = true;
        self.error = None;
        self.pending = None;
        self.request = Arc::new(());
        let request = self.request.clone();
        let path = self.path.clone();
        Effect::Task(Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    if let Some((snapshot, index)) = remove {
                        snapshot.remove(index)?;
                    }
                    Snapshot::read(&path).map(Arc::new)
                })
                .await
                .log_panic("app.properties.xattrs")
                .map_err(io::Error::other)
                .and_then(|result| result)
                .map_err(|e| e.to_string())
            },
            move |result| message(Action::Finished(request.clone(), result)),
        ))
    }

    pub(super) fn update(&mut self, action: Action) -> Option<Effect> {
        match action {
            Action::Finished(request, result) if Arc::ptr_eq(&self.request, &request) => {
                self.busy = false;
                match result {
                    Ok(snapshot) => self.snapshot = Some(snapshot),
                    Err(error) => self.error = Some(error),
                }
            }
            Action::Open if !self.visible => {
                self.visible = true;
                if !self.busy {
                    self.snapshot = None;
                    return Some(self.run(None));
                }
            }
            Action::Back => {
                self.pending = None;
                self.visible = false;
            }
            _ if self.busy || !self.visible => (),
            Action::Ask(index)
                if self
                    .snapshot
                    .as_ref()
                    .is_some_and(|s| index < s.names.len()) =>
            {
                self.pending = Some(index)
            }
            Action::Cancel => self.pending = None,
            Action::Delete(index) if self.pending == Some(index) => {
                return Some(self.run(Some((self.snapshot.clone()?, index))));
            }
            _ => (),
        }
        None
    }

    pub(super) fn view(&self, tokens: &'static Tokens) -> Element<'_, Message> {
        let header = row![
            prose(t!("props.xattrs"))
                .color(tokens.accent)
                .width(iced::Fill),
            layout::secondary_button(t!("props.xattr_back"), Some(message(Action::Back)))
        ]
        .align_y(iced::Alignment::Center);
        column![
            header,
            scrollable(self.rows(tokens))
                .width(iced::Fill)
                .height(iced::Fill)
        ]
        .spacing(12)
        .into()
    }

    fn rows(&self, tokens: &'static Tokens) -> Element<'_, Message> {
        let mut rows = column![]
            .spacing(6)
            // Leave room for the window's vertical scrollbar beside the remove buttons.
            .padding(iced::Padding::default().right(16));
        if self.busy {
            let status = if self.snapshot.is_none() {
                t!("props.loading")
            } else {
                t!("props.running")
            };
            return rows.push(prose(status)).into();
        }
        if let Some(error) = &self.error {
            rows = rows.push(prose(error).color(tokens.status.danger));
        }
        if let Some(snapshot) = &self.snapshot {
            if snapshot.names.is_empty() {
                rows = rows.push(prose(t!("props.xattrs_empty")));
            }
            for (index, attr) in snapshot.names.iter().enumerate() {
                let name = attr.to_string_lossy();
                let wrap = |s: String| prose(s).wrapping(text::Wrapping::WordOrGlyph);
                let mut item = column![wrap(name.to_string()).color(tokens.accent)]
                    .spacing(3)
                    .width(iced::Fill);
                if self.pending == Some(index) {
                    item = item
                        .push(
                            wrap(t!("props.xattr_confirm", name = name))
                                .color(tokens.status.danger),
                        )
                        .push(
                            row![
                                layout::secondary_button(
                                    t!("props.xattr_cancel"),
                                    Some(message(Action::Cancel))
                                ),
                                layout::secondary_icon_button(
                                    Icon::Delete,
                                    t!("props.xattr_confirm_delete"),
                                    Some(message(Action::Delete(index)))
                                )
                            ]
                            .spacing(6),
                        );
                    rows = rows.push(item);
                } else {
                    rows = rows.push(
                        row![
                            item,
                            layout::secondary_icon_button(
                                Icon::Delete,
                                t!("props.xattr_delete"),
                                Some(message(Action::Ask(index)))
                            )
                        ]
                        .align_y(iced::Alignment::Center)
                        .spacing(8),
                    );
                }
            }
        }
        rows.into()
    }
}

#[cfg(test)]
#[path = "xattrs_tests.rs"]
mod tests;
