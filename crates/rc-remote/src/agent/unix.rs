//! The agent transport: the Unix socket in `SSH_AUTH_SOCK`, which is what an SSH agent listens
//! on for macOS.

use std::path::Path;

use russh::keys::{Error, agent::client::AgentClient};

use super::AgentConnection;

pub(super) async fn connect_socket(path: &Path) -> Result<AgentConnection, Error> {
    Ok(AgentClient::connect_uds(path).await?.dynamic())
}
