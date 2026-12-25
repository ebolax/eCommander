//! Which terminal a panel shows: `panel.toggle_terminal`, `panel.show_files`, `terminal.show`,
//! `terminal.maximize`, and what a panel shows after its shell ended or was closed.
//!
//! Each folder tab shows its files or one of its terminal sessions ([`PanelView`]). The session it shows
//! is kept while it shows its files, so the toggle returns to the same shell; when that session
//! ends or is closed, the tab shows its newest other running session, or its files when it has
//! none. Turning to the terminal sends the shell to the panel's folder, turning back shows the
//! shell's folder in the panel, each as its setting says (`terminal_sync.rs`, RC-040-04).

use rc_term::{TermError, TermId};
use rc_vfs::{BackendId, VfsPath};

use super::terminal::Terminal;
use crate::{
    Engine, EngineError, EngineEvent, Outcome, PanelChange, PanelId, PanelView, TabId, TerminalInfo,
};

impl Engine {
    /// The session `panel` shows in its terminal view, or will show when it turns to it again.
    #[must_use]
    pub fn shown_terminal(&self, panel: PanelId) -> Option<TermId> {
        self.state().tabs.set(panel).active_tab().shown
    }

    /// The terminal sessions of `panel`, oldest first: the tabs of its terminal view.
    #[must_use]
    pub fn panel_terminals(&self, panel: PanelId) -> Vec<TerminalInfo> {
        self.infos(|entry| entry.panel == panel)
    }

    pub(super) fn active_terminal_tab(&self, panel: PanelId) -> TabId {
        self.state().tabs.set(panel).active_tab().id
    }

    pub(super) fn shown_sessions(&self) -> [Option<TermId>; 2] {
        let state = self.state();
        PanelId::BOTH.map(|panel| state.tabs.set(panel).active_tab().shown)
    }

    /// Sessions offered in the current folder tab. Keep shells from closed tabs
    /// accessible for explicit selection without reusing them on a toggle.
    #[must_use]
    pub fn tab_terminals(&self, panel: PanelId) -> Vec<TerminalInfo> {
        let (active, tabs) = {
            let state = self.state();
            let set = state.tabs.set(panel);
            (
                set.active_tab().id,
                set.tabs().iter().map(|tab| tab.id).collect::<Vec<_>>(),
            )
        };
        self.infos(|entry| {
            entry.panel == panel && (entry.tab == active || !tabs.contains(&entry.tab))
        })
    }

    /// A full swap keeps each session's tab ID. Otherwise only the two active folders
    /// move, including their hidden shells, and each takes the destination tab's ID.
    pub(crate) fn swap_terminal_panels(&self, active_tabs: Option<[TabId; 2]>) {
        for entry in self.terminals().values_mut() {
            if let Some(tabs) = active_tabs {
                if entry.tab != tabs[entry.panel.index()] {
                    continue;
                }
                entry.tab = tabs[entry.panel.other().index()];
            }
            entry.panel = entry.panel.other();
        }
    }

    /// Starting a shell can take longer than switching tabs. Only change the
    /// live panel when the tab that requested the shell is still active.
    pub(super) fn select_session(&self, panel: PanelId, tab: TabId, terminal: TermId) {
        {
            let mut state = self.state();
            let set = state.tabs.set_mut(panel);
            let Some(index) = set.index_of(tab) else {
                return;
            };
            let owner = &mut set.tabs_mut()[index];
            owner.shown = Some(terminal);
            owner.terminal_visible = true;
            if index != set.active() {
                return;
            }
            state.panel_mut(panel).view = PanelView::Terminal;
        }
        self.publish(EngineEvent::Panel {
            panel,
            change: PanelChange::View,
        });
    }

    /// `panel.toggle_terminal`: a panel showing its files shows its terminal - the session it
    /// showed if that still runs and fits the folder, else its newest running one that fits,
    /// else a new shell in the panel's folder (the distribution's in a mounted Linux volume, else the
    /// default profile; the sessions that do not fit stay as tabs); a panel showing its
    /// terminal shows its files, and the shell keeps running.
    pub(crate) async fn toggle_terminal(
        &self,
        panel: Option<PanelId>,
    ) -> Result<Outcome, EngineError> {
        let id = self.resolve(panel);
        if self.state().panel(id).view == PanelView::Terminal {
            return Ok(self.show_files(Some(id)).await);
        }
        let (folder, tab, shown) = {
            let state = self.state();
            let active = state.tabs.set(id).active_tab();
            (state.panel(id).path.clone(), active.id, active.shown)
        };
        match self.running_session(tab, shown, |entry| fits(entry, &folder)) {
            Some(terminal) => {
                self.select_session(id, tab, terminal);
                self.terminal_follows_panel(id).await;
                Ok(Outcome::Panel(self.snapshot(Some(id))))
            }
            None => {
                self.open_terminal_in(id, folder, None, None).await?;
                Ok(Outcome::Panel(self.snapshot(Some(id))))
            }
        }
    }

    /// `terminal.maximize` (RC-040-05): the window is asked to lay the panel's terminal over both
    /// panels, or to show both again. A panel showing its files turns to its terminal first, as
    /// `panel.toggle_terminal` does (a shell starts when none fits); the toggle is the window's.
    pub(crate) async fn maximize_terminal(
        &self,
        panel: Option<PanelId>,
    ) -> Result<Outcome, EngineError> {
        let id = self.resolve(panel);
        if self.state().panel(id).view != PanelView::Terminal {
            self.toggle_terminal(Some(id)).await?;
        }
        self.publish(EngineEvent::MaximizeTerminal { panel: id });
        Ok(Outcome::Panel(self.snapshot(Some(id))))
    }

    /// `panel.show_files`: the panel shows its files - in the folder its shell last reported,
    /// when it follows the terminal; its terminal keeps running. Returning to the same folder
    /// reads it again because file watching is suspended while the terminal is shown.
    pub(crate) async fn show_files(&self, panel: Option<PanelId>) -> Outcome {
        let id = self.resolve(panel);
        let was_terminal = self.state().panel(id).view == PanelView::Terminal;
        self.set_view(id, PanelView::Files);
        if was_terminal {
            let previous = self.state().panel(id).path.clone();
            self.panel_follows_terminal(id).await;
            // Following another folder already lists it; otherwise catch changes made while
            // this panel's file list was hidden, independently of watcher/focus settings.
            let same_folder = self.state().panel(id).path == previous;
            if same_folder && let Err(error) = self.refresh(Some(id)).await {
                tracing::debug!(
                    code = error.code(),
                    "the returning file list could not be refreshed"
                );
            }
        }
        Outcome::Panel(self.snapshot(Some(id)))
    }

    /// `terminal.show`: the panel the session belongs to shows it.
    ///
    /// # Errors
    ///
    /// `terminal_not_found`, or `terminal_exited` for a session whose program has ended.
    pub(crate) async fn show_terminal(&self, terminal: TermId) -> Result<Outcome, EngineError> {
        let (panel, owner) = {
            let sessions = self.terminals();
            let entry = sessions
                .get(&terminal)
                .ok_or(TermError::NotFound(terminal))?;
            if entry.session.state().is_exited() {
                return Err(TermError::Exited.into());
            }
            (entry.panel, entry.tab)
        };
        let (active, exists) = {
            let state = self.state();
            let set = state.tabs.set(panel);
            (set.active_tab().id, set.index_of(owner).is_some())
        };
        if exists && owner != active {
            self.select_tab(Some(panel), owner).await?;
        }
        let tab = if exists {
            owner
        } else {
            // Explicitly selecting a shell left by a closed folder tab adopts it here.
            self.terminals()
                .get_mut(&terminal)
                .ok_or(TermError::NotFound(terminal))?
                .tab = active;
            active
        };
        let turned = self.state().panel(panel).view == PanelView::Files;
        self.select_session(panel, tab, terminal);
        if turned {
            // Only a panel turning from its files: a tab switch leaves each shell where it is.
            self.terminal_follows_panel(panel).await;
        }
        Ok(Outcome::Panel(self.snapshot(Some(panel))))
    }

    /// Change the active tab's view without forgetting its selected shell.
    pub(super) fn set_view(&self, id: PanelId, view: PanelView) -> Outcome {
        let snapshot = {
            let mut state = self.state();
            let active = state.active == id;
            let tab = state.tabs.set_mut(id).active_tab_mut();
            tab.terminal_visible = view == PanelView::Terminal;
            let panel = state.panel_mut(id);
            panel.view = view;
            panel.snapshot(id, active)
        };
        self.publish(EngineEvent::Panel {
            panel: id,
            change: PanelChange::View,
        });
        Outcome::Panel(snapshot)
    }

    /// The program of `terminal` ended: its panel turns away from it.
    pub(super) fn terminal_ended(&self, terminal: TermId) {
        let ended = self
            .terminals()
            .get_mut(&terminal)
            .map(|entry| (entry.panel, entry.tab, std::mem::take(&mut entry.images)));
        let Some((panel, tab, images)) = ended else {
            // Closed already; the close turned the panel.
            return;
        };
        self.remove_images(images);
        self.session_gone(terminal, panel, tab);
    }

    /// After `terminal` of `panel` ended or was closed: a panel that showed it shows its newest
    /// other running session, or its files when it has none.
    pub(super) fn session_gone(&self, terminal: TermId, panel: PanelId, tab: TabId) {
        let next = self.running_session(tab, None, |entry| entry.session.id() != terminal);
        {
            let mut state = self.state();
            let set = state.tabs.set_mut(panel);
            let Some(index) = set.index_of(tab) else {
                return;
            };
            let owner = &mut set.tabs_mut()[index];
            if owner.shown != Some(terminal) {
                return;
            }
            owner.shown = next;
            if next.is_none() {
                owner.terminal_visible = false;
            }
            if index != set.active() {
                return;
            }
            if next.is_none() && state.panel(panel).view == PanelView::Terminal {
                state.panel_mut(panel).view = PanelView::Files;
            }
        }
        self.publish(EngineEvent::Panel {
            panel,
            change: PanelChange::View,
        });
    }

    /// The session `panel` should show: the one it shows while that runs, else its newest
    /// running one; only sessions `wanted` accepts.
    fn running_session(
        &self,
        tab: TabId,
        shown: Option<TermId>,
        wanted: impl Fn(&Terminal) -> bool,
    ) -> Option<TermId> {
        let running: Vec<TermId> = self
            .terminals()
            .values()
            .filter(|entry| entry.tab == tab && !entry.session.state().is_exited())
            .filter(|&entry| wanted(entry))
            .map(|entry| entry.session.id())
            .collect();
        shown
            .filter(|terminal| running.contains(terminal))
            .or_else(|| running.last().copied())
    }
}

#[cfg(test)]
#[path = "terminal_view_tests.rs"]
mod tests;

/// Whether the toggle may show `entry` for the panel folder `folder`: a shell of this machine only
/// in a folder of its own system (or the one it is in), so a PowerShell tab is not reused in a
/// of another system - a fitting shell opens beside it. An SSH shell
/// and a panel on a server keep the old rule: any running session.
fn fits(entry: &Terminal, folder: &VfsPath) -> bool {
    folder.backend != BackendId::Local
        || entry.remote.is_some()
        || entry.session.fits_folder(&folder.path)
}
