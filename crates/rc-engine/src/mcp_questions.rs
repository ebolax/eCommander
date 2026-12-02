//! MCP question state (RC-010-13) - stubbed out with MCP support removed.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use crate::{CommandClass, PanelId};

#[path = "mcp_grants.rs"]
mod grants;

#[path = "mcp_pins.rs"]
mod pins;
pub(crate) use pins::check as check_mcp_pin;

#[path = "mcp_judged.rs"]
mod judged;
pub(crate) use judged::check_judged_queue;

pub const MAX_MCP_QUESTIONS: usize = 0;

pub const MAX_SHOWN_CHARS: usize = 1000;

/// A tool call waiting for the person's decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpQuestion {
    pub id: u64,
    pub tool: String,
    pub class: CommandClass,
    pub arguments: Vec<McpArgument>,
    pub panel: McpPanelContext,
    pub session: Option<McpSessionOffer>,
}

impl McpQuestion {
    #[must_use]
    pub fn offers_session(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpSessionOffer {
    Session,
    Minutes(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpArgument {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpPanelContext {
    pub panel: PanelId,
    pub path: String,
    pub entries: Vec<String>,
    pub selection: bool,
    pub more: usize,
}

/// What the gate asks about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpAsk {
    pub tool: String,
    pub class: CommandClass,
    pub arguments: Vec<McpArgument>,
    pub panel: Option<PanelId>,
    pub cursor: bool,
    pub session: Option<McpSessionOffer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpAnswer {
    Allow,
    AllowForSession,
    Deny,
}

/// How a question ended, for the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpVerdict {
    Allowed,
    AllowedForSession,
    Denied,
    TimedOut,
    NoWindow,
    Busy,
}

/// Stub desk with no state.
#[derive(Default)]
pub(crate) struct McpDesk {}
