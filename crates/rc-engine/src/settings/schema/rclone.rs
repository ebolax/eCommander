//! Global rclone configuration, edited on Programs independently of ordinary copy filters.
//! New operations read these settings; already queued jobs retain their captured values.

use super::{SettingKind, SettingPage, SettingSpec};

pub const RCLONE_COMMAND_KEY: &str = "rclone.command";
pub const RCLONE_EXCLUDES_KEY: &str = "rclone.excludes";
pub const RCLONE_CLEAN_METADATA_KEY: &str = "rclone.clean_metadata";

pub(super) const COMMAND: SettingSpec = SettingSpec {
    key: RCLONE_COMMAND_KEY,
    page: SettingPage::Programs,
    kind: SettingKind::Path { default: "" },
    label: "setting.rclone.command",
    help: "setting.rclone.command.help",
    protected: true,
    restart: false,
};

pub(super) const EXCLUDES: SettingSpec = SettingSpec {
    key: RCLONE_EXCLUDES_KEY,
    page: SettingPage::Programs,
    // Reuse the bounded line editor/validator; patterns remain rclone syntax, not panel masks.
    kind: SettingKind::MaskLines { default: "" },
    label: "setting.rclone.excludes",
    help: "setting.rclone.excludes.help",
    protected: false,
    restart: false,
};

pub(super) const CLEAN_METADATA: SettingSpec = SettingSpec {
    key: RCLONE_CLEAN_METADATA_KEY,
    page: SettingPage::Programs,
    kind: SettingKind::Bool { default: false },
    label: "setting.rclone.clean_metadata",
    help: "setting.rclone.clean_metadata.help",
    protected: false,
    restart: false,
};

#[cfg(test)]
#[path = "rclone_tests.rs"]
mod tests;
