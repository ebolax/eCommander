//! MCP grants (RC-010-27) - stubbed out with MCP support removed.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use crate::{ConnectionId, Engine};

pub const MAX_MCP_GRANTS: usize = 0;

/// A grant that allowed a tool for a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpGrant {}

impl Engine {
    /// Revokes any grants an MCP session gave for calls on `connection`. No-op without MCP.
    pub fn revoke_mcp_connection_grants(&self, _connection: ConnectionId) {}
}
