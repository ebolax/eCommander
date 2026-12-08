//! Custom column sets for the file list: entry fields, titles, widths, alignment and folder
//! masks for automatic view switching. Specs are versioned JSON checked at every boundary;
//! the standard full view retains its fixed columns and width settings.

mod auto;
mod error;
mod panel;
mod spec;
mod store;
mod view;

pub(crate) use auto::FolderRule;
pub use auto::{AutoDefault, mask_matches, matching_set};
pub use error::ColumnSetError;
pub use panel::PanelColumns;
pub use spec::{
    Align, Column, ColumnSet, ColumnSetId, ColumnSetSpec, ColumnSetsOutcome, Field, MAX_COLUMNS,
    MAX_MASK_CHARS, MAX_MASKS, MAX_NAME_CHARS, MAX_SETS, MAX_SPEC_BYTES, MAX_TITLE_CHARS,
    MAX_WIDTH, MIN_WIDTH, SPEC_VERSION, clean_name,
};

/// Whether a panel entering a folder switches to the set whose mask matches it (Total
/// Commander's "Auto switch mode", `cm_ToggleAutoViewModeSwitch`).
pub const AUTO_SWITCH_KEY: &str = "columns.auto_switch";

/// What a panel shows where no set's mask matches: `unchanged` (the default), `full` or `brief`
/// ([`AutoDefault`]).
pub const AUTO_DEFAULT_KEY: &str = "columns.auto_default";
