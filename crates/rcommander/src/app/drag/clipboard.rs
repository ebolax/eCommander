//! File clipboard actions use the effective shortcuts (Cmd+C/X/V by default). Copy and cut
//! retain the active file-panel selection or cursor entry; Paste submits the clipboard files
//! to the existing operations queue. Remote entries can be fetched for copying; cut keeps its
//! local-only safeguards. Native pasteboard state stays outside the engine.

use std::{path::PathBuf, sync::Arc};

use rc_engine::{Chord, PanelId, PanelView, VfsPath};

use super::{
    DragMsg, TempArea,
    dropped::Origin,
    fetch::{self, Purpose},
    temp, wrap,
};
use crate::{
    app::{App, Effect},
    i18n::t,
    platform::clipboard_files::{self, ClipboardFiles, Content},
    recover::LogPanic as _,
};

impl App {
    /// File clipboard shortcuts follow the effective keymap, including removals.
    pub(in crate::app) fn clipboard_key(&mut self, chord: &Chord) -> Option<Vec<Effect>> {
        let name = self
            .keymap
            .window_key(chord, self.pane(self.active).state.view)?;
        matches!(
            name,
            "clipboard_copy_files" | "clipboard_cut_files" | "clipboard_paste_files"
        )
        .then(|| name.to_owned())
        .map(|name| self.clipboard_action(&name))
    }

    /// Named clipboard actions retain the file-panel guard and native clipboard ownership.
    pub(in crate::app) fn clipboard_action(&mut self, name: &str) -> Vec<Effect> {
        self.panel_clipboard(self.active, name)
    }

    pub(in crate::app) fn panel_clipboard(&mut self, panel: PanelId, name: &str) -> Vec<Effect> {
        if self.pane(panel).state.view != PanelView::Files || !clipboard_files::AVAILABLE {
            return Vec::new();
        }
        match name {
            "clipboard_copy_files" => self.copy_files(panel, false),
            "clipboard_cut_files" => self.copy_files(panel, true),
            "clipboard_paste_files" => paste(panel, self.pane(panel).state.path.clone()),
            _ => Vec::new(),
        }
    }

    /// Ctrl+C (`cut` false) or Ctrl+X: the entries of `panel` onto the clipboard.
    fn copy_files(&mut self, panel: PanelId, cut: bool) -> Vec<Effect> {
        let pane = self.pane(panel);
        let names = pane.chosen_names();
        if names.is_empty() {
            return Vec::new();
        }
        let folder = pane.state.path.clone();
        if !fetch::remote(&folder) {
            let paths = names.iter().map(|name| folder.path.join(name)).collect();
            return self.put_on_clipboard(paths, cut);
        }
        if cut {
            self.pane_mut(panel)
                .show_error(t!("clipboard.cut_remote").to_owned());
            return Vec::new();
        }
        self.fetch(panel, names, Purpose::Clipboard)
    }

    /// Puts `paths` on the clipboard, to be copied (or, `cut`, moved) where they are pasted.
    pub(super) fn put_on_clipboard(&mut self, paths: Vec<PathBuf>, cut: bool) -> Vec<Effect> {
        let count = paths.len();
        clipboard_files::write(ClipboardFiles { paths, cut })
            .map(|task| Effect::Task(task.map(move |ok| wrap(DragMsg::Copied { count, cut, ok }))))
            .into_iter()
            .collect()
    }

    /// The clipboard took the files, or did not.
    pub(super) fn copied(&mut self, count: usize, cut: bool, ok: bool) {
        if !ok {
            let active = self.active;
            self.pane_mut(active)
                .show_error(t!("clipboard.failed").to_owned());
        } else if cut {
            self.show_info(t!("clipboard.cut", count = count));
        } else {
            self.show_info(t!("clipboard.copied", count = count));
        }
    }

    pub(super) fn pasted(
        &mut self,
        panel: PanelId,
        folder: VfsPath,
        result: Result<Option<Paste>, ()>,
    ) -> Vec<Effect> {
        if self.pane(panel).state.path != folder {
            self.show_info(t!("clipboard.folder_changed").to_owned());
            return Vec::new();
        }
        match result {
            Ok(Some(Paste::Files(files))) => {
                self.copy_in(panel, files.paths, files.cut, Origin::Paste)
            }
            Ok(Some(Paste::Staged(path, area))) => {
                self.copy_in(panel, vec![path], false, Origin::Staged(area))
            }
            Ok(None) => {
                self.show_info(t!("clipboard.no_files").to_owned());
                Vec::new()
            }
            Err(()) => {
                self.pane_mut(panel)
                    .show_error(t!("clipboard.prepare_failed").to_owned());
                Vec::new()
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum Paste {
    Files(ClipboardFiles),
    Staged(PathBuf, Arc<TempArea>),
}

fn stage(content: Content) -> Result<Paste, ()> {
    match content {
        Content::Files(files) => Ok(Paste::Files(files)),
        Content::Image(image) => stage_file("Clipboard.png", |path| image.into_rgba8().save(path)),
        Content::Text(text) => stage_file("Clipboard.txt", |path| {
            std::fs::write(path, text.as_bytes())
        }),
    }
}

fn stage_file<E: std::fmt::Display>(
    name: &str,
    write: impl FnOnce(&std::path::Path) -> Result<(), E>,
) -> Result<Paste, ()> {
    let mut area = TempArea::default();
    let folder = temp::make_session(&std::env::temp_dir())
        .map_err(|error| tracing::warn!(%error, "clipboard staging failed"))?;
    let path = folder.join(name);
    area.set_session(folder);
    write(&path).map_err(|error| tracing::warn!(%error, "clipboard file write failed"))?;
    Ok(Paste::Staged(path, Arc::new(area)))
}

fn paste(panel: PanelId, folder: VfsPath) -> Vec<Effect> {
    let read = async {
        tokio::task::spawn_blocking(|| clipboard_files::read()?.map(stage).transpose())
            .await
            .log_panic("app.clipboard_read")
            .unwrap_or(Err(()))
    };
    vec![Effect::Task(iced::Task::perform(read, move |result| {
        wrap(DragMsg::Pasted(panel, folder.clone(), result))
    }))]
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
