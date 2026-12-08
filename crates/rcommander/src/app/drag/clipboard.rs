//! File clipboard actions use the effective shortcuts (Cmd+C/X/V by default). Copy and cut
//! retain the active file-panel selection or cursor entry; Paste submits the clipboard files
//! to the existing operations queue. Remote entries can be fetched for copying; cut keeps its
//! local-only safeguards. Native pasteboard state stays outside the engine.

use std::path::PathBuf;

use rc_engine::{Chord, PanelId, PanelView};

use super::{
    DragMsg,
    dropped::Origin,
    fetch::{self, Purpose},
    wrap,
};
use crate::{
    app::{App, Effect},
    i18n::t,
    platform::clipboard_files::{self, ClipboardFiles},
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
        if self.pane(self.active).state.view != PanelView::Files || !clipboard_files::AVAILABLE {
            return Vec::new();
        }
        match name {
            "clipboard_copy_files" => self.copy_files(self.active, false),
            "clipboard_cut_files" => self.copy_files(self.active, true),
            "clipboard_paste_files" => paste(),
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

    /// What Ctrl+V found: files go into the active panel's folder, as a drop there would.
    pub(super) fn pasted(&mut self, files: Option<ClipboardFiles>) -> Vec<Effect> {
        let Some(files) = files.filter(|files| !files.paths.is_empty()) else {
            self.show_info(t!("clipboard.no_files").to_owned());
            return Vec::new();
        };
        let active = self.active;
        self.copy_in(active, files.paths, files.cut, Origin::Paste)
    }
}

/// Ctrl+V: reads the clipboard; [`DragMsg::Pasted`] brings what it holds.
fn paste() -> Vec<Effect> {
    clipboard_files::read()
        .map(|task| Effect::Task(task.map(|files| wrap(DragMsg::Pasted(files)))))
        .into_iter()
        .collect()
}
