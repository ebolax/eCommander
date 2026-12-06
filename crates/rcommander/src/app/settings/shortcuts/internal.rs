//! Internal command entry feeds the existing recorder, conflict handling and settings draft.

use iced::{
    Alignment, Element, Length,
    widget::{Id, column, operation, row, text_input},
};
use rc_engine::{Chord, Keymap, user_commands::tc_names};

use super::{Recording, Selected, ShortcutsMsg, page_message};
use crate::{
    app::{App, Effect, Message},
    i18n::t,
    theme::{self, Tokens, fit, focus, icon::Icon, layout},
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
    let input = input.trim();
    let name = tc_names::row_of(input).unwrap_or(input);
    if !Keymap::shared_standard()
        .bindings()
        .iter()
        .any(|row| row.name == name)
        && !tc_names::TC_NAMES.iter().any(|(_, row)| *row == name)
    {
        return None;
    }
    let mut map = Keymap::shared_standard().clone();
    map.assign(Chord::plain("F12")?, name).ok()?;
    Some(name.to_owned())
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
                return vec![Effect::Task(operation::focus(Id::new(
                    "shortcuts.internal",
                )))];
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
    let field = text_input(t!("settings.shortcuts.internal.placeholder"), input)
        .id("shortcuts.internal")
        .on_input(|value| page_message(ShortcutsMsg::Internal(InternalKeyMsg::Edit(value))))
        .on_submit(message(InternalKeyMsg::Record))
        .style(theme::text_field)
        .font(theme::UI_FONT)
        .size(theme::TEXT_SIZE)
        .padding([5, 8])
        .width(Length::Fill);
    let field = layout::keyed(focus::Stop::field(field, caption), caption);
    column![
        fit::prose(t!("settings.shortcuts.internal.help")).color(tokens.text_secondary),
        row![layout::caption(caption, None), field]
            .spacing(8)
            .align_y(Alignment::Center),
        row![
            layout::secondary_icon_button(
                Icon::Shortcut,
                t!("settings.shortcuts.user_command.record"),
                (!input.trim().is_empty()).then(|| message(InternalKeyMsg::Record))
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
