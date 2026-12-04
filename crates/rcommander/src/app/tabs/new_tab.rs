//! A new tab from the empty strip beside a panel's tabs (RC-010-03), where a browser's tab bar
//! answers a double click the same way. The tab is the panel's own `tabs.open`, so the strip of
//! the panel without the keyboard opens its own tab and takes the keyboard with it.

use rc_engine::{Command, OpenTabRequest, PanelId};

use crate::app::{App, Effect};

impl App {
    /// A double click on the empty strip of `panel`'s tab row: a new tab there.
    pub(in crate::app) fn new_tab(&mut self, panel: PanelId) -> Vec<Effect> {
        let mut commands = self.activate(panel);
        commands.push(Command::OpenTab(OpenTabRequest {
            panel: Some(panel),
            ..OpenTabRequest::default()
        }));
        vec![Effect::Dispatch(panel, commands)]
    }
}

#[cfg(test)]
#[path = "new_tab_tests.rs"]
mod tests;
