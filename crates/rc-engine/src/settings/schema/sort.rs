//! Folder name ordering, including punctuation-aware case folding and Turkish Alphabetical
//! order alongside the legacy choices. Numeric comparison remains an independent switch.

use super::{Choice, SettingKind, SettingPage, SettingSpec};

/// Which order names follow, including the retained legacy choices.
pub const SORT_NAMES_KEY: &str = "sort.names";
/// Whether runs of digits in names compare by their value.
pub const SORT_NUMBERS_KEY: &str = "sort.numbers_by_value";

const ORDERS: &[Choice] = &[
    Choice {
        value: "with_punctuation",
        label: "setting.sort.names.with_punctuation",
    },
    Choice {
        value: "alphabetical",
        label: "setting.sort.names.alphabetical",
    },
    Choice {
        value: "windows",
        label: "setting.sort.names.windows",
    },
    Choice {
        value: "linux",
        label: "setting.sort.names.linux",
    },
    Choice {
        value: "by_target",
        label: "setting.sort.names.by_target",
    },
];

pub(super) const SORT_NAMES: SettingSpec = SettingSpec {
    key: SORT_NAMES_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Choice {
        choices: ORDERS,
        default: "with_punctuation",
    },
    label: "setting.sort.names",
    help: "setting.sort.names.help",
    protected: false,
    restart: false,
};

pub(super) const SORT_NUMBERS: SettingSpec = SettingSpec {
    key: SORT_NUMBERS_KEY,
    page: SettingPage::Folders,
    kind: SettingKind::Bool { default: true },
    label: "setting.sort.numbers_by_value",
    help: "setting.sort.numbers_by_value.help",
    protected: false,
    restart: false,
};
