pub mod client;
pub mod server;

use crate::model::{AdapterCapabilities, ClipboardItem, StoreStats, WindowEvent};
use serde::{Deserialize, Serialize};

pub const IPC_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcEnvelope<T> {
    pub v: u32,
    #[serde(flatten)]
    pub payload: T,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum IpcRequest {
    Status,
    Pause {
        seconds: u64,
    },
    Clear {
        scope: crate::model::ClearScope,
    },
    RecentClipboard {
        limit: usize,
    },
    RecentWindows {
        limit: usize,
    },
    GetClipboardItem {
        id: String,
    },
    GetClipboardImageBytes {
        id: String,
    },
    SearchContext {
        query: String,
        source_type: crate::model::SourceType,
        since_minutes: u64,
        content_type: Option<String>,
    },
    WriteScratchpad {
        name: String,
        content: String,
        mode: String,
    },
    GetScratchpad {
        name: String,
    },
    ListScratchpads,
    Now,
    /// Test-only event injection; gated by CTXPANE_ALLOW_TEST_INJECT=1.
    InjectTestClipboard {
        source_app: String,
        window_title: String,
        content: String,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusResponse {
    pub store: StoreStats,
    pub capabilities: AdapterCapabilities,
    pub current_window: Option<WindowEvent>,
    pub latest_clipboard: Option<ClipboardItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OkResponse<T> {
    pub ok: bool,
    pub data: T,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrResponse {
    pub ok: bool,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum IpcResponse<T> {
    Ok(OkResponse<T>),
    Err(ErrResponse),
}
