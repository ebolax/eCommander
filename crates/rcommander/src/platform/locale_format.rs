//! The local date and time formats of the multi-rename tool's `[d]` and `[t]` (RC-100-96).
//!
//! Windows read the user's short date and time pattern from the country settings
//! (`windows/locale_format.rs`), as Total Commander does. macOS keeps its formats in
//! `NSLocale`, which this app does not ask, so the engine writes `yyyy-MM-dd` and `HH:mm:ss`.

/// The short date and the time format the system pictures; none here.
pub fn formats() -> (Option<String>, Option<String>) {
    (None, None)
}
