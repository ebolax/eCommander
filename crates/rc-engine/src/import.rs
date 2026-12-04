//! Reading connections that other tools already know, for the connection manager's import (RC-050-06).
//! Where Total Commander keeps its files (RC-050-09); used by the button bar import and the
//! ignore list. The connection and hotlist import from Total Commander is removed (owner decision).

pub(crate) mod bounded_read;
pub mod ssh_config;
pub mod ssh_config_apply;
pub mod ssh_config_path;
pub mod tc_ini;
pub mod tc_password;
pub mod total_commander;
pub mod total_commander_commands;
pub mod total_commander_path;
