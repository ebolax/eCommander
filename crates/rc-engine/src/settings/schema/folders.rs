//! Startup folders and the file-panel Escape preference on Settings > Folders.

use super::{LEFT_START_KEY, RIGHT_START_KEY, SettingKind, SettingPage, SettingSpec};

pub const ESCAPE_DESELECT_KEY: &str = "selection.escape_deselects_all";
pub const OVERWRITE_TIME_DIFF_KEY: &str = "transfer.overwrite_time_diff_sec";

pub(super) const ESCAPE_DESELECT: SettingSpec = SettingSpec {
    key: ESCAPE_DESELECT_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Bool { default: true },
    label: "setting.selection.escape_deselects_all",
    help: "setting.selection.escape_deselects_all.help",
    protected: false,
    restart: false,
};

pub(super) const OVERWRITE_TIME_DIFF: SettingSpec = SettingSpec {
    key: OVERWRITE_TIME_DIFF_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Int {
        min: 0,
        max: 3600,
        default: 2,
    },
    label: "setting.transfer.overwrite_time_diff_sec",
    help: "setting.transfer.overwrite_time_diff_sec.help",
    protected: false,
    restart: false,
};

pub(super) const LEFT_START: SettingSpec = SettingSpec {
    key: LEFT_START_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Path { default: "" },
    label: "setting.folders.left_start",
    help: "setting.folders.left_start.help",
    protected: false,
    restart: true,
};

pub(super) const RIGHT_START: SettingSpec = SettingSpec {
    key: RIGHT_START_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Path { default: "" },
    label: "setting.folders.right_start",
    help: "setting.folders.right_start.help",
    protected: false,
    restart: true,
};
