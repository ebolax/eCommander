//! One alphabetic internal-command catalogue shared by every command form and shortcuts.

use std::fmt;

use iced::{Element, Length, widget::pick_list};
use rc_engine::{Chord, Keymap, user_commands::tc_names};

use super::all_commands;
use crate::{
    app::Message,
    i18n::t,
    theme::{self, focus, layout},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct Choice {
    pub name: &'static str,
    pub row: &'static str,
    pub description: String,
}

impl fmt::Display for Choice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} - {}", self.name, self.description)
    }
}

/// Use the same binding validation as persistence, without introducing default shortcuts.
pub(in crate::app) fn assignable_row(input: &str) -> Option<String> {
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

pub(in crate::app) fn choices(assignable_only: bool) -> Vec<Choice> {
    all_commands()
        .into_iter()
        .filter(|command| !assignable_only || assignable_row(command.row).is_some())
        .map(|command| Choice {
            name: command.tc_name,
            row: command.row,
            description: command.description,
        })
        .collect()
}

/// The command's name and description are visible together; arrows also change selection.
pub(in crate::app) fn view<'a>(
    current: Option<&str>,
    assignable_only: bool,
    on_select: impl Fn(String) -> Message + 'a,
    label: &str,
) -> Element<'a, Message> {
    let options = choices(assignable_only);
    let selected = options
        .iter()
        .find(|option| {
            current.is_some_and(|value| {
                option.name.eq_ignore_ascii_case(value.trim()) || option.row == value.trim()
            })
        })
        .cloned();
    let pick = move |choice: Choice| on_select(choice.name.to_owned());
    let moves = focus::moves(&options, selected.as_ref(), &pick);
    let list = pick_list(options, selected, pick)
        .placeholder(t!("internal_cmd.choose"))
        .text_size(theme::TEXT_SIZE)
        .width(Length::Fill);
    layout::keyed(focus::Stop::pick(list, label, moves), label)
}

#[cfg(test)]
#[path = "picker_tests.rs"]
mod tests;
