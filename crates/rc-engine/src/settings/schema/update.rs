//! The self-update's setting keys (RC-100-05 ... RC-100-07). The rows are no longer shown in the
//! settings dialog, but the engine's update config reads them if they are stored.

/// Whether rCommander checks by itself; "Check now" always works.
pub const UPDATE_CHECK_KEY: &str = "update.check_enabled";
/// Hours between two checks.
pub const UPDATE_INTERVAL_KEY: &str = "update.check_interval_hours";
/// `stable` or `beta`; until a person chooses, the running version's (a pre-release reads beta).
pub const UPDATE_CHANNEL_KEY: &str = "update.channel";
/// A mirror's https folder; empty for the official GitHub releases.
pub const UPDATE_SOURCE_KEY: &str = "update.source";
/// Empty for the system's proxy, `direct`, or `http(s)://host:port` without a login.
pub const UPDATE_PROXY_KEY: &str = "update.proxy";
/// Whether the first start after an update shows its notes once.
pub const UPDATE_WHATS_NEW_KEY: &str = "update.whats_new_after_update";
/// `off`, `on_quit` or `when_idle` (RC-100-07); `on_quit` unless a person chose.
pub const UPDATE_AUTO_KEY: &str = "update.auto_install";
/// Minutes without input before `when_idle` restarts into the update.
pub const UPDATE_IDLE_KEY: &str = "update.idle_minutes";
/// Days the newest database copy stays after a proven update; 0 keeps it for good.
pub const UPDATE_RETENTION_KEY: &str = "update.backup_retention_days";
