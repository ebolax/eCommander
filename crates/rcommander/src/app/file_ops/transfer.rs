//! Guard panel-to-panel transfers before opening or submitting their dialog.

use rc_engine::{FileDialog, PanelId};

use super::{Submit, run};
use crate::{
    app::{App, Effect},
    i18n::t,
};

impl App {
    pub(super) fn refuse_same_panel_transfer(&mut self, panel: PanelId, kind: FileDialog) -> bool {
        if matches!(kind, FileDialog::Copy | FileDialog::Move)
            && self.pane(panel).state.path == self.pane(panel.other()).state.path
        {
            self.show_info(t!("ops.same_panel_folder").to_owned());
            return true;
        }
        false
    }

    /// OK in the dialog: its command, or the reason it has none shown in the dialog. "Queue"
    /// (F2) puts a copy or move into the chosen queue list and remembers it (RC-010-15).
    pub(super) fn start(&mut self, background: bool) -> Vec<Effect> {
        if let Some((panel, kind)) = self.file_ops.dialog.as_ref().map(|d| (d.panel, d.kind))
            && self.refuse_same_panel_transfer(panel, kind)
        {
            self.file_ops.dialog = None;
            return Vec::new();
        }
        let Some(dialog) = &mut self.file_ops.dialog else {
            return Vec::new();
        };
        if dialog.kind == FileDialog::RcloneSync {
            return self.start_rclone(background);
        }
        let submitted = if background && dialog.queues() {
            self.file_ops.queue_target = dialog.queue;
            dialog.submit_queued()
        } else {
            dialog.submit()
        };
        let (command, follow) = match submitted {
            Ok(submitted) => submitted,
            Err(code) => {
                dialog.error = Some(code);
                return Vec::new();
            }
        };
        let (panel, kind) = (dialog.panel, dialog.kind);
        let mask = dialog
            .supports_file_mask()
            .then(|| dialog.file_mask.clone());
        let mut effects = self.remember_transfer_mask(mask.as_deref());
        self.file_ops.dialog = None;
        if kind == FileDialog::NewText {
            // No job: the file is made and handed to the editor at once.
            let mut commands = vec![command];
            commands.extend(run::follow_commands(panel, &follow, !self.engine.panel(panel).is_feed()));
            return vec![Effect::Dispatch(panel, commands)];
        }
        effects.push(Effect::Ops(Submit {
            panel,
            command,
            follow,
            background,
        }));
        effects
    }
}

#[cfg(test)]
#[path = "transfer_tests.rs"]
mod tests;
