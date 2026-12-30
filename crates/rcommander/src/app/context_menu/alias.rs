use super::{App, ContextMessage, Effect, Message, PanelId, Task};
use crate::recover::LogPanic as _;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) fn paths(folder: &Path, names: &[String]) -> Option<Arc<[PathBuf]>> {
    if names.is_empty()
        || !names
            .iter()
            .all(|name| Path::new(name).file_name() == Some(name.as_ref()))
    {
        return None;
    }
    Some(names.iter().map(|name| folder.join(name)).collect())
}

impl App {
    pub(in crate::app) fn make_alias_for_selection(&self) -> Vec<Effect> {
        let pane = self.pane(self.active);
        paths(&pane.state.path.path, &pane.chosen_names())
            .map_or_else(Vec::new, |paths| vec![create(self.active, paths)])
    }
}

pub(super) fn create(panel: PanelId, paths: Arc<[PathBuf]>) -> Effect {
    Effect::Task(Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                let mut first_error = None;
                for path in paths.iter() {
                    if let Err(error) = rc_vfs::LocalFs::make_alias(path) {
                        first_error.get_or_insert_with(|| format!("{}: {error}", path.display()));
                    }
                }
                first_error
            })
            .await
            .log_panic("app.context_menu.alias")
            .unwrap_or_else(|error| Some(error.to_string()))
        },
        move |error| Message::ContextMenu(ContextMessage::AliasesCreated(panel, error)),
    ))
}
