//! The bar "Default" of the first start (RC-100-87, owner 2026-11-07): rows of the standard
//! keymap and UI actions, grouped by separators. The store refreshes recognized untouched
//! historical seeds. Both layers share the rows so new and stored bars agree.

use super::{BarButton, BarItem, BarSpec, ButtonAction, SPEC_VERSION};
use crate::user_commands::{CommandKind, CommandRef};

/// The bar's name, as the migration stores it.
pub const DEFAULT_BAR_NAME: &str = "Default";

/// The keymap rows of the bar, `None` a separator.
pub const DEFAULT_ROWS: &[Option<&str>] = rc_db::DEFAULT_BUTTON_BAR_ROWS;

/// The bar "Default".
#[must_use]
pub fn default_spec() -> BarSpec {
    let items = DEFAULT_ROWS
        .iter()
        .map(|row| match row {
            Some(row) => BarItem::Button(BarButton {
                action: ButtonAction::Command(CommandRef {
                    kind: CommandKind::Internal,
                    command: (*row).to_owned(),
                    ..CommandRef::default()
                }),
                icon: None,
                tooltip: String::new(),
            }),
            None => BarItem::Separator,
        })
        .collect();
    BarSpec {
        version: SPEC_VERSION,
        items,
    }
}

#[cfg(test)]
#[path = "default_bar_tests.rs"]
mod tests;
