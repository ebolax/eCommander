//! Ignore-list settings shared by panels, search and queued operations.

use std::{path::PathBuf, sync::Arc};

use rc_vfs::{EntryKind, VfsPath};

use crate::{
    Engine, PanelId,
    ignore_list::{
        IGNORE_ENABLED_KEY, IGNORE_ENTRIES_KEY, IgnoreList, active as active_ignore_list,
        set_active,
    },
    settings::stored_setting,
};

/// Bound the work needed to describe ignored entries in a delete confirmation.
const MAX_IGNORE_WALK: usize = 200_000;

impl Engine {
    /// The ignore list as the settings say: in force for the panels, the search and the copies
    /// while `ignore_list.enabled` is on. Read at startup and when these settings change.
    pub(crate) async fn read_panel_list_settings(&self) {
        let Ok(db) = self.db() else {
            return;
        };
        let list = if crate::settings::stored_bool(db, IGNORE_ENABLED_KEY).await {
            let entries = stored_setting(db, IGNORE_ENTRIES_KEY).await;
            let text = entries
                .as_ref()
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            Some(Arc::new(IgnoreList::parse(text)))
        } else {
            None
        };
        self.apply_ignore_list(list);
    }

    /// The ignore list changed: read it again and refresh both panels.
    pub(crate) async fn panel_lists_changed(&self) {
        self.read_panel_list_settings().await;
        for panel in PanelId::BOTH {
            if let Err(error) = self.refresh(Some(panel)).await {
                tracing::debug!(code = error.code(), "a panel was not read again");
            }
        }
    }

    /// `list` in force from now on - `None` hides nothing - for the panels and the queue.
    pub(crate) fn apply_ignore_list(&self, list: Option<Arc<IgnoreList>>) {
        set_active(list);
        let rule = active_ignore_list().map(|list| list as Arc<dyn rc_ops::IgnoreRule>);
        self.inner.ops.set_ignore(rule);
    }

    /// How many entries the ignore list in force hides below the entries `names` of panel
    /// `panel` - an ignored folder counted once, not entered: what the delete question names, as
    /// a delete takes them along (RC-100-92). 0 while no list is in force. A walk past
    /// [`MAX_IGNORE_WALK`] entries answers with what it counted so far.
    pub async fn ignored_below(&self, panel: PanelId, names: &[String]) -> u64 {
        let Some(list) = active_ignore_list() else {
            return 0;
        };
        let folder = self.state().panel(panel).path.clone();
        let Ok(vfs) = self.vfs(&folder) else {
            return 0;
        };
        let mut pending: Vec<PathBuf> = names.iter().map(|name| folder.path.join(name)).collect();
        let (mut hidden, mut seen) = (0, 0);
        while let Some(dir) = pending.pop() {
            let Ok(entries) = vfs.list(&dir).await else {
                continue;
            };
            let at = VfsPath {
                backend: folder.backend.clone(),
                path: dir.clone(),
            };
            for entry in entries {
                seen += 1;
                if list.hides(&at, &entry) {
                    hidden += 1;
                } else if entry.kind == EntryKind::Dir {
                    pending.push(dir.join(&entry.name));
                }
            }
            if seen >= MAX_IGNORE_WALK {
                break;
            }
        }
        hidden
    }
}
