//! User-command choices read the existing shared catalogue, with stable names beside tooltips.

use std::fmt;

use iced::{Element, Length, widget::pick_list};
use rc_engine::UserCommand;

use crate::{
    app::Message,
    i18n::t,
    theme::{self, focus, layout},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct Choice {
    pub name: String,
    pub description: String,
}

impl fmt::Display for Choice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name)?;
        if !self.description.is_empty() {
            write!(formatter, " - {}", self.description)?;
        }
        Ok(())
    }
}

/// Sort by command identity rather than tooltip, so every selector uses the same ordering.
pub(in crate::app) fn choices(commands: &[UserCommand]) -> Vec<Choice> {
    let mut options: Vec<_> = commands
        .iter()
        .map(|command| Choice {
            name: command.name.clone(),
            description: command.tooltip.trim().to_owned(),
        })
        .collect();
    options.sort_by_cached_key(|option| option.name.to_ascii_lowercase());
    options
}

pub(in crate::app) fn view<'a>(
    current: Option<&str>,
    on_select: impl Fn(String) -> Message + 'a,
    label: &str,
) -> Element<'a, Message> {
    let options = choices(&super::known::commands());
    let selected = options
        .iter()
        .find(|option| current.is_some_and(|value| option.name.eq_ignore_ascii_case(value.trim())))
        .cloned();
    let placeholder = if options.is_empty() {
        t!("user_commands.picker.empty")
    } else {
        t!("user_commands.picker.choose")
    };
    let pick = move |choice: Choice| on_select(choice.name);
    let moves = focus::moves(&options, selected.as_ref(), &pick);
    let list = pick_list(options, selected, pick)
        .placeholder(placeholder)
        .text_size(theme::TEXT_SIZE)
        .width(Length::Fill);
    layout::keyed(focus::Stop::pick(list, label, moves), label)
}

#[cfg(test)]
#[path = "picker_tests.rs"]
mod tests;
