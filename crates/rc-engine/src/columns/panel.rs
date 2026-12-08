//! How a panel's column view was chosen: manually or by a folder mask.

use super::ColumnSetId;

/// A panel's column view beyond its list mode.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PanelColumns {
    /// A manual choice stays until a different folder mask matches.
    pub manual: bool,
    /// The set whose mask matched the folder shown; `None` when none did.
    pub rule: Option<ColumnSetId>,
}
