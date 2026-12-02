//! MCP panel pins (RC-080-34) - stubbed out with MCP support removed.

#![allow(dead_code)]

use std::future::Future;

use rc_vfs::VfsPath;

use crate::{Engine, EngineError, PanelId};

/// A panel's folder as the question showed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpPin {
    pub panel: PanelId,
    pub path: VfsPath,
}

/// A panel as the gate froze it before asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpFrozenPanel {
    pub panel: PanelId,
    pub path: VfsPath,
    pub other: VfsPath,
    pub names: Vec<String>,
    pub context: super::McpPanelContext,
}

/// Runs `future`, one MCP tool call the person allowed, with `pins` held. Now a no-op.
pub async fn with_mcp_pins<F: Future>(_: Vec<McpPin>, future: F) -> F::Output {
    future.await
}

pub(crate) fn current_pins() -> Option<Vec<McpPin>> {
    None
}

pub(crate) fn pinned(_panel: PanelId) -> Option<VfsPath> {
    None
}

pub(crate) fn check(_panel: PanelId, _path: &VfsPath) -> Result<(), EngineError> {
    Ok(())
}

impl Engine {
    pub async fn pin_mcp_panels<F: Future>(&self, future: F) -> F::Output {
        future.await
    }

    pub fn mcp_folder(&self, panel: PanelId) -> VfsPath {
        self.state().panel(panel).path.clone()
    }

    pub fn freeze_mcp_panel(&self, _panel: PanelId, _cursor: bool) -> McpFrozenPanel {
        let state = self.state();
        let path = state.panel(PanelId::Left).path.clone();
        let other = state.panel(PanelId::Right).path.clone();
        McpFrozenPanel {
            panel: PanelId::Left,
            path: path.clone(),
            other,
            names: Vec::new(),
            context: super::McpPanelContext {
                panel: PanelId::Left,
                path: String::new(),
                entries: Vec::new(),
                selection: false,
                more: 0,
            },
        }
    }
}
