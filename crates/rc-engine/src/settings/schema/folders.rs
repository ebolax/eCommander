//! Startup folders and overwrite time tolerance on Settings > Folders.

use super::{LEFT_START_KEY, RIGHT_START_KEY, SettingKind, SettingPage, SettingSpec};

pub const INTERNAL_IMAGES_KEY: &str = "folders.internal_images";

pub(super) const INTERNAL_IMAGES: SettingSpec = SettingSpec {
    key: INTERNAL_IMAGES_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Bool { default: false },
    label: "setting.folders.internal_images",
    help: "setting.folders.internal_images.help",
    protected: false,
    restart: false,
};

pub const PROPERTIES_AUTO_COUNT_KEY: &str = "properties.auto_count_sizes";

pub(super) const PROPERTIES_AUTO_COUNT: SettingSpec = SettingSpec {
    key: PROPERTIES_AUTO_COUNT_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Bool { default: true },
    label: "setting.properties.auto_count_sizes",
    help: "setting.properties.auto_count_sizes.help",
    protected: false,
    restart: false,
};

pub const QUEUE_SOUND_KEY: &str = "queue.completion_sound";

pub(super) const QUEUE_SOUND: SettingSpec = SettingSpec {
    key: QUEUE_SOUND_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Bool { default: true },
    label: "setting.queue.completion_sound",
    help: "setting.queue.completion_sound.help",
    protected: false,
    restart: false,
};

pub const OVERWRITE_TIME_DIFF_KEY: &str = "transfer.overwrite_time_diff_sec";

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
