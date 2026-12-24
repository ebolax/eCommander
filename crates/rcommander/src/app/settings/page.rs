//! The settings dialog's pages ([`Page`]), in its order.

/// The dialog's pages, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Appearance,
    Folders,
    /// Keyboard interaction and menu shortcut display.
    Keyboard,
    /// Every key in a table, to change (RC-100-21).
    Shortcuts,
    Terminal,
    /// The trusted SSH host keys and FTPS certificates (RC-050-07).
    HostKeys,
    Retention,
    /// The external viewer and editor (RC-010-07).
    Programs,
    /// Copies and moves: buffer and how many run at once (RC-060-05).
    Transfers,
}

impl Page {
    pub const ALL: [Self; 9] = [
        Self::Appearance,
        Self::Folders,
        Self::Keyboard,
        Self::Shortcuts,
        Self::Terminal,
        Self::HostKeys,
        Self::Retention,
        Self::Programs,
        Self::Transfers,
    ];
}
