//! Editable transfer masks with a shared, bounded history. The input stays an ordinary
//! text field so Enter, selection and the dialog focus ring keep their existing behavior.

use iced::{
    Element, Length,
    widget::{pick_list, row, space, stack, text_input},
};
use rc_db::Db;

use super::{Dialog, FileOpsMsg, wrap};
use crate::{
    app::{App, Effect, Message, mru},
    i18n::t,
    theme::{self, focus},
};

pub(in crate::app) async fn load(db: &Db) -> Vec<String> {
    match db.get::<Vec<String>>(mru::TRANSFER_MASKS.key).await {
        Ok(Some(stored)) => normalized(stored),
        _ => Vec::new(),
    }
}

fn normalized(stored: Vec<String>) -> Vec<String> {
    mru::TRANSFER_MASKS.sanitized(
        stored
            .into_iter()
            .map(|entry| entry.trim().to_owned())
            .collect(),
    )
}

pub(super) fn field<'a>(dialog: &'a Dialog, history: &'a [String]) -> Element<'a, Message> {
    // field-label: ops.file_mask is the visible caption in view::dialog_card.
    let input = text_input("*.*", &dialog.file_mask)
        .style(theme::text_field)
        .id("rcommander.file_ops.mask")
        .on_input(|mask| wrap(FileOpsMsg::FileMask(mask)))
        .on_submit(wrap(FileOpsMsg::Start { background: false }))
        .font(theme::UI_FONT)
        .size(theme::TEXT_SIZE)
        .padding([6, 8])
        .width(Length::Fill);
    if history.is_empty() {
        return input.into();
    }
    let choose = |mask| wrap(FileOpsMsg::FileMask(mask));
    let selected = history.iter().find(|mask| **mask == dialog.file_mask);
    let moves = focus::moves(history, selected, &choose);
    let list = pick_list(history, None::<&String>, choose)
        .font(theme::UI_FONT)
        .text_size(theme::TEXT_SIZE)
        .padding([6, 8])
        .width(Length::Fill);
    // Let the menu span the entire field while exposing only its arrow beside the input.
    // The top text field captures text-area clicks; the space leaves arrow clicks to the list.
    stack![
        focus::Stop::pick(list, t!("ops.file_mask_history"), moves),
        row![input, space().width(32)],
    ]
    .width(Length::Fill)
    .into()
}

impl App {
    pub(super) fn remember_transfer_mask(&mut self, mask: Option<&str>) -> Vec<Effect> {
        let Some(mask) = mask.map(str::trim).filter(|mask| !mask.is_empty()) else {
            return Vec::new();
        };
        mru::TRANSFER_MASKS.remember(&mut self.file_ops.mask_history, mask);
        self.db
            .clone()
            .map(|db| {
                Effect::Task(mru::TRANSFER_MASKS.save_task(db, self.file_ops.mask_history.clone()))
            })
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
#[path = "mask_history_tests.rs"]
mod tests;
