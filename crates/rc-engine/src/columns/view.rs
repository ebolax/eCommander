//! Manual column-view selection and the folder rules that choose views automatically.

use rc_vfs::VfsPath;
use serde_json::Value;

use super::{AUTO_DEFAULT_KEY, AUTO_SWITCH_KEY, AutoDefault, FolderRule, matching_set};
use crate::{
    Engine, EngineError, EngineEvent, ListMode, Outcome, PanelChange, PanelId,
    settings::{stored_bool, stored_setting},
    shown_path,
};

impl Engine {
    /// What decides the mode of a panel entering `path`: the sets there are, the switch, the
    /// default and the set whose mask matches. Without a database nothing switches.
    pub(crate) async fn folder_rule(&self, path: &VfsPath) -> FolderRule {
        let Ok(db) = self.db() else {
            return FolderRule::default();
        };
        let Ok(sets) = self.column_sets().await else {
            return FolderRule::default();
        };
        let enabled = stored_bool(db, AUTO_SWITCH_KEY).await;
        let default = stored_setting(db, AUTO_DEFAULT_KEY)
            .await
            .as_ref()
            .and_then(Value::as_str)
            .map_or_else(AutoDefault::default, AutoDefault::from_setting);
        let matched = if enabled && sets.iter().any(|set| !set.spec.masks.is_empty()) {
            matching_set(&sets, &self.shown_location(path).await)
        } else {
            None
        };
        FolderRule {
            known: Some(sets.iter().map(|set| set.id).collect()),
            enabled,
            default,
            matched,
        }
    }

    /// `path` as the path line shows it: `sftp://<connection>/<path>` and `ftp://...` on a
    /// server, the archive file's path with the path inside appended in an archive.
    async fn shown_location(&self, path: &VfsPath) -> String {
        if path.backend.is_server()
            && let Some((name, written)) = self.connection_writer(path).await
        {
            return written(&name, &path.path);
        }
        shown_path(path).display().to_string()
    }

    /// `panel.set_view`: full, brief, a column set (one that exists) or the
    /// thumbnails, chosen by hand - it stays until the panel enters a folder of another set's
    /// mask.
    pub(crate) async fn set_list_mode(
        &self,
        panel: Option<PanelId>,
        mode: ListMode,
    ) -> Result<Outcome, EngineError> {
        if let ListMode::Custom { set } = mode {
            self.read_column_set(set).await?;
        }
        let id = self.resolve(panel);
        // A panel showing its tree shows its files again (RC-100-88).
        let outcome = self.show_mode(id, mode).await?;
        Ok(self.leave_tree(outcome))
    }

    async fn show_mode(&self, id: PanelId, mode: ListMode) -> Result<Outcome, EngineError> {
        let snapshot = {
            let mut state = self.state();
            let active = state.active == id;
            let panel = state.panel_mut(id);
            panel.mode = mode;
            panel.columns.manual = true;
            panel.snapshot(id, active)
        };
        self.publish(EngineEvent::Panel {
            panel: id,
            change: PanelChange::Listing,
        });
        Ok(Outcome::Panel(snapshot))
    }

    /// `panel.toggle_auto_columns`: the automatic switch on or off, stored.
    pub(crate) async fn toggle_auto_columns(&self) -> Result<Outcome, EngineError> {
        let on = self.setting_on(AUTO_SWITCH_KEY).await;
        self.set_setting(AUTO_SWITCH_KEY, &Value::Bool(!on)).await
    }
}
