//! Authoritative menu marks. Panel choices follow the active panel; persistent switches are
//! read only at startup/on setting events, never on each frame or menu opening.

use rc_engine::{ListMode, PanelView, SortKey, tree::SeparateTree};

use crate::app::App;

#[cfg(test)]
#[path = "checks_tests.rs"]
mod tests;

const IDS: &[&str] = &[
    "view_full",
    "view_brief",
    "view_thumbnails",
    "sort_name",
    "sort_ext",
    "sort_date",
    "sort_size",
    "panel.toggle_hidden",
    "file_filter_all",
    "panel.file_filter",
    "panel.toggle_ignore_list",
    "panel.show_tree",
    "panel.cycle_separate_tree",
    "terminal.maximize",
    "toggle_bar.button_bar",
    "toggle_bar.vertical_button_bar",
    "panel.toggle_auto_columns",
    "panel.branch_view",
    "panel.toggle_terminal",
];

pub(super) fn checkable(id: &str) -> bool {
    IDS.contains(&id)
}

impl App {
    pub(in crate::app) fn menu_checks(&self) -> Vec<(&'static str, bool)> {
        let panel = &self.pane(self.active).state;
        let files = panel.view == PanelView::Files;
        let settings = &self.dialog_windows.menu_bar;
        let mut checks: Vec<_> = IDS
            .iter()
            .map(|&id| {
                let checked = match id {
                    "view_full" => files && panel.mode == ListMode::Full,
                    "view_brief" => files && panel.mode == ListMode::Brief,
                    "view_thumbnails" => files && panel.mode == ListMode::Thumbnails,
                    "sort_name" => panel.sort.key == SortKey::Name,
                    "sort_ext" => panel.sort.key == SortKey::Ext,
                    "sort_date" => panel.sort.key == SortKey::Date,
                    "sort_size" => panel.sort.key == SortKey::Size,
                    "panel.toggle_hidden" => panel.show_hidden,
                    "file_filter_all" => panel.filter.files.is_all(),
                    "panel.file_filter" => !panel.filter.files.is_all(),
                    "panel.toggle_ignore_list" => settings.ignore_list,
                    "panel.show_tree" => panel.view == PanelView::Tree,
                    "panel.cycle_separate_tree" => self.tree.mode != SeparateTree::Off,
                    "terminal.maximize" => self.maximized().is_some(),
                    "toggle_bar.button_bar" => self.button_bar.settings.horizontal,
                    "toggle_bar.vertical_button_bar" => self.button_bar.settings.vertical,
                    "panel.toggle_auto_columns" => settings.automatic_columns,
                    "panel.branch_view" => files && panel.flat.is_some(),
                    "panel.toggle_terminal" => panel.view == PanelView::Terminal,
                    _ => false,
                };
                (id, checked)
            })
            .collect();
        checks.extend(self.resize.sets().iter().map(|set| {
            (
                super::super::column_sets::menu_id(set.id),
                files && panel.mode == ListMode::Custom { set: set.id },
            )
        }));
        checks
    }
}
