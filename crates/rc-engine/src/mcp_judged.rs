//! MCP judged queues (RC-080-42) - stubbed out with MCP support removed.

#![allow(dead_code)]

use std::future::Future;

use crate::EngineError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpJudged {}

/// Runs `future` under the judged queue state. Now a no-op.
pub async fn with_mcp_judged<F: Future>(_: McpJudged, future: F) -> F::Output {
    future.await
}

/// Refuses a saved list that was judged but is no longer the same.
pub(crate) fn check_judged_queue<S: AsRef<str>>(_: i64, _: &[S]) -> Result<(), EngineError> {
    Ok(())
}
