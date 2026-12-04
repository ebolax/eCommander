//! The question after a lost graphics device (`crate::gpu_loss`).
//!
//! Windows had a message box of its own that drew without the app's surface
//! (`windows/gpu_loss.rs`); macOS gives us none once the device is gone, so the window stays as
//! it is and the app does not offer a restart.

/// Asks whether to restart eCommander and waits for the answer; `false` without a message box.
pub fn ask_restart(_title: &str, _text: &str) -> bool {
    false
}
