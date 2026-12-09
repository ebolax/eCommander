//! Git change marks in file lists. Git runs only after the person enables a scope.
//! The executable is discovered from the system PATH.

use super::{Choice, SettingKind, SettingPage, SettingSpec};

/// Where git runs for the panels' folders: `off`, `local`, `local_network`.
pub const GIT_STATUS_KEY: &str = "panels.git_status";
const SCOPES: &[Choice] = &[
    Choice {
        value: "off",
        label: "setting.panels.git_status.off",
    },
    Choice {
        value: "local",
        label: "setting.panels.git_status.local",
    },
    Choice {
        value: "local_network",
        label: "setting.panels.git_status.local_network",
    },
];

pub(super) const STATUS: SettingSpec = SettingSpec {
    key: GIT_STATUS_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Choice {
        choices: SCOPES,
        default: "off",
    },
    label: "setting.panels.git_status",
    help: "setting.panels.git_status.help",
    protected: true,
    restart: false,
};
