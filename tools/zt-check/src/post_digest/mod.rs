//! Post-digest structural and model audits internalized into `zt-check` (`cli` feature).
//!
//! These checks are strictly read-only and live outside the process-free write-gate core,
//! so they never alter `RULE_VERSION` or require rebuilding/restarting `zt.exe` while still
//! reusing `core`, `text`, `formal`, and `empirical` in-process.

pub mod charts;
pub mod draft_diff;
pub mod network;
pub mod premises;
pub mod settings;
pub mod stage;
pub mod tree;
pub(crate) mod triage;

use crate::mcp::{Zt, reply_error, reply_text};
use anyhow::{Context, Result, bail};
use serde_json::Value;

/// The bulk tools return a typed read limit. Other read failures remain errors.
pub(crate) fn bounded_read(zt: &mut Zt, tool: &str, args: Value) -> Result<Option<Value>> {
    let mut reply = zt.request(tool, args)?;
    let error = reply_error(&reply);
    let payload = match reply.pointer_mut("/result/structuredContent").filter(|value| !value.is_null()) {
        Some(value) => Ok(value.take()),
        None => serde_json::from_str::<Value>(&reply_text(&reply)),
    };
    if payload.as_ref().is_ok_and(|value| value["code"] == "read_limit") {
        return Ok(None);
    }
    if let Some(message) = error {
        bail!("{tool}: {message}");
    }
    Ok(Some(payload.with_context(|| format!("{tool}: the answer is not JSON"))?))
}
