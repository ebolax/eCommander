//! Selection-group buttons need the same UI-owned mask prompt as the Mark menu.

use rc_engine::{ButtonAction, ButtonBarId, Command, CommandKind, MaskRequest};

use crate::app::{App, Effect};

impl App {
    pub(super) fn activate_bar_button(&mut self, bar: ButtonBarId, index: usize) -> Vec<Effect> {
        let command = self
            .button_bar
            .bar(bar)
            .and_then(|bar| bar.spec.items.get(index))
            .and_then(super::BarItem::button)
            .and_then(|button| match &button.action {
                ButtonAction::Command(action) if action.kind == CommandKind::Internal => {
                    let rows = action.rows();
                    let [row] = rows.as_slice() else {
                        return None;
                    };
                    let lower = row.to_ascii_lowercase();
                    let row = rc_engine::user_commands::tc_names::row_of(&lower).unwrap_or(row);
                    let request = MaskRequest {
                        panel: None,
                        mask: None,
                    };
                    match row {
                        "panel.select_by_mask" => Some(Command::SelectByMask(request)),
                        "panel.deselect_by_mask" => Some(Command::DeselectByMask(request)),
                        _ => None,
                    }
                }
                _ => None,
            });
        // The engine's mask-less commands intentionally default to *.*; asking is the UI's job.
        // Keep programs and command sequences on their existing engine execution path.
        match command {
            Some(command) => self.run_bound(command),
            None => vec![self.run_button(bar, index, Vec::new())],
        }
    }
}

#[cfg(test)]
#[path = "activate_tests.rs"]
mod tests;
