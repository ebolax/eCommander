//! Drive switching, refresh and device visibility.

use super::{Choice, SettingKind, SettingPage, SettingSpec};

/// Which folder to open when selecting a drive.
pub const DRIVE_SWITCH_KEY: &str = "drives.switch_to";

pub(super) const DRIVE_SWITCH: SettingSpec = SettingSpec {
    key: DRIVE_SWITCH_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Choice {
        choices: &[
            Choice {
                value: "last_visited",
                label: "setting.drives.switch_to.last_visited",
            },
            Choice {
                value: "other_panel",
                label: "setting.drives.switch_to.other_panel",
            },
            Choice {
                value: "root",
                label: "setting.drives.switch_to.root",
            },
        ],
        default: "last_visited",
    },
    label: "setting.drives.switch_to",
    help: "setting.drives.switch_to.help",
    protected: false,
    restart: false,
};

/// Whether coming back from another program reads the panels on local drives again.
pub const REFRESH_ON_FOCUS_KEY: &str = "panels.refresh_on_focus";
/// Whether that also reads panels on network drives and shares again.
pub const REFRESH_ON_FOCUS_NETWORK_KEY: &str = "panels.refresh_on_focus_network";

pub(super) const REFRESH_ON_FOCUS: SettingSpec = SettingSpec {
    key: REFRESH_ON_FOCUS_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Bool { default: true },
    label: "setting.panels.refresh_on_focus",
    help: "setting.panels.refresh_on_focus.help",
    protected: false,
    restart: false,
};

pub(super) const REFRESH_ON_FOCUS_NETWORK: SettingSpec = SettingSpec {
    key: REFRESH_ON_FOCUS_NETWORK_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Bool { default: false },
    label: "setting.panels.refresh_on_focus_network",
    help: "setting.panels.refresh_on_focus_network.help",
    protected: false,
    restart: false,
};

/// Whether the drive bar lists portable devices (phones, tablets, cameras over MTP).
pub const PORTABLE_DEVICES_KEY: &str = "drives.portable_devices";

pub(super) const PORTABLE_DEVICES: SettingSpec = SettingSpec {
    key: PORTABLE_DEVICES_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Bool { default: true },
    label: "setting.drives.portable_devices",
    help: "setting.drives.portable_devices.help",
    protected: false,
    restart: false,
};

/// Whether the panels say that a transfer onto a portable device is running (RC-110-16).
pub const DEVICE_TRANSFER_HINT_KEY: &str = "panels.device_transfer_hint";

pub(super) const DEVICE_TRANSFER_HINT: SettingSpec = SettingSpec {
    key: DEVICE_TRANSFER_HINT_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Bool { default: true },
    label: "setting.panels.device_transfer_hint",
    help: "setting.panels.device_transfer_hint.help",
    protected: false,
    restart: false,
};

/// Whether the drive bar shows each open connection as a button of its own (RC-110-38).
pub const SHOW_CONNECTIONS_KEY: &str = "drive_bar.show_connections";

pub(super) const SHOW_CONNECTIONS: SettingSpec = SettingSpec {
    key: SHOW_CONNECTIONS_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Bool { default: true },
    label: "setting.drive_bar.show_connections",
    help: "setting.drive_bar.show_connections.help",
    protected: false,
    restart: false,
};
