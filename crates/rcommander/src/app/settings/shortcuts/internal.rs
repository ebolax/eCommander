//! Internal command entry feeds the existing recorder, conflict handling and settings draft.

use iced::{
    Alignment, Element,
    widget::{column, row},
};

use super::{Recording, Selected, ShortcutsMsg, page_message};
use crate::{
    app::{App, Effect, Message, internal_command::picker},
    i18n::t,
    theme::{Tokens, fit, icon::Icon, layout},
};

#[derive(Debug, Clone)]
pub enum InternalKeyMsg {
    Open,
    Edit(String),
    Record,
    Cancel,
}

/// Resolve aliases and canonical row names through the same validation used on reload.
fn resolve(input: &str) -> Option<String> {
    picker::assignable_row(input)
}

impl App {
    pub(in crate::app::settings) fn internal_key_message(
        &mut self,
        message: InternalKeyMsg,
    ) -> Vec<Effect> {
        let Some(dialog) = self.settings.as_mut() else {
            return Vec::new();
        };
        let page = &mut dialog.shortcuts;
        match message {
            InternalKeyMsg::Open if page.recording.is_none() && page.asking.is_none() => {
                page.adding = None;
                page.adding_workspace = None;
                page.adding_command = None;
                page.adding_internal = Some(String::new());
                dialog.note = None;
            }
            InternalKeyMsg::Edit(input) => {
                if let Some(value) = page.adding_internal.as_mut() {
                    *value = input;
                    dialog.note = None;
                }
            }
            InternalKeyMsg::Record => {
                if let Some(input) = page.adding_internal.as_ref() {
                    if let Some(name) = resolve(input) {
                        page.adding_internal = None;
                        page.search.clear();
                        page.selected = Some(Selected {
                            name,
                            keys: String::new(),
                        });
                        page.recording = Some(Recording::Add);
                        dialog.note = None;
                    } else {
                        dialog.note =
                            Some((t!("settings.shortcuts.internal.invalid").to_owned(), true));
                    }
                }
            }
            InternalKeyMsg::Cancel => page.adding_internal = None,
            InternalKeyMsg::Open => {}
        }
        Vec::new()
    }
}

pub fn panel<'a>(input: &str, tokens: &'static Tokens) -> Element<'a, Message> {
    let message = |msg| page_message(ShortcutsMsg::Internal(msg));
    let caption = t!("settings.shortcuts.internal.command");
    let field = picker::view(
        Some(input),
        true,
        |value| page_message(ShortcutsMsg::Internal(InternalKeyMsg::Edit(value))),
        caption,
    );
    column![
        fit::prose(t!("settings.shortcuts.internal.help")).color(tokens.text_secondary),
        row![layout::caption(caption, None), field]
            .spacing(8)
            .align_y(Alignment::Center),
        row![
            layout::secondary_icon_button(
                Icon::Shortcut,
                t!("settings.shortcuts.user_command.record"),
                resolve(input).map(|_| message(InternalKeyMsg::Record))
            ),
            layout::secondary_icon_button(
                Icon::Close,
                t!("settings.shortcuts.user_command.cancel"),
                Some(message(InternalKeyMsg::Cancel))
            ),
        ]
        .spacing(layout::BUTTON_SPACING),
    ]
    .spacing(8)
    .into()
}

#[cfg(test)]
#[path = "internal_tests.rs"]
mod tests;
