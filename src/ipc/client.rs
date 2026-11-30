use crate::ipc::{IpcRequest, StatusResponse};
use anyhow::{Context, Result};
use std::path::Path;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

async fn send_request<T: serde::de::DeserializeOwned>(
    socket: &Path,
    req: &IpcRequest,
) -> Result<T> {
    let mut stream = UnixStream::connect(socket).await.map_err(|e| {
        anyhow::anyhow!(
            "ctxpane daemon is not running or socket unavailable at {}: {e}. Start it with `ctxpane daemon`.",
            socket.display()
        )
    })?;
    let mut payload = serde_json::to_value(req)?;
    if let serde_json::Value::Object(ref mut m) = payload {
        m.insert("v".to_string(), serde_json::json!(1));
    }
    let mut line = serde_json::to_string(&payload)?;
    line.push('\n');
    stream.write_all(line.as_bytes()).await?;
    stream.shutdown().await?;
    let mut reader = BufReader::new(stream);
    let mut resp_line = String::new();
    reader.read_line(&mut resp_line).await?;
    let value: serde_json::Value = serde_json::from_str(&resp_line)
        .with_context(|| format!("invalid IPC response: {resp_line}"))?;
    if value.get("ok").and_then(|v| v.as_bool()) == Some(false) {
        let msg = value
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown IPC error");
        anyhow::bail!(msg.to_string());
    }
    let data = value.get("data").cloned().unwrap_or(value);
    Ok(serde_json::from_value(data)?)
}

pub async fn status(socket: &Path) -> Result<StatusResponse> {
    send_request(socket, &IpcRequest::Status).await
}

pub async fn pause(socket: &Path, seconds: u64) -> Result<serde_json::Value> {
    send_request(socket, &IpcRequest::Pause { seconds }).await
}

pub async fn clear(socket: &Path, scope: crate::model::ClearScope) -> Result<serde_json::Value> {
    send_request(socket, &IpcRequest::Clear { scope }).await
}

pub async fn inject_test_clipboard(
    socket: &Path,
    source_app: &str,
    window_title: &str,
    content: &str,
) -> Result<serde_json::Value> {
    send_request(
        socket,
        &IpcRequest::InjectTestClipboard {
            source_app: source_app.to_string(),
            window_title: window_title.to_string(),
            content: content.to_string(),
        },
    )
    .await
}

pub async fn write_scratchpad(
    socket: &Path,
    name: &str,
    content: &str,
    mode: &str,
) -> Result<serde_json::Value> {
    send_request(
        socket,
        &IpcRequest::WriteScratchpad {
            name: name.to_string(),
            content: content.to_string(),
            mode: mode.to_string(),
        },
    )
    .await
}

pub async fn get_scratchpad(socket: &Path, name: &str) -> Result<Option<crate::model::Scratchpad>> {
    send_request(
        socket,
        &IpcRequest::GetScratchpad {
            name: name.to_string(),
        },
    )
    .await
}

pub async fn list_scratchpads(socket: &Path) -> Result<Vec<crate::model::Scratchpad>> {
    send_request(socket, &IpcRequest::ListScratchpads).await
}

pub async fn recent_clipboard(
    socket: &Path,
    limit: usize,
) -> Result<Vec<crate::model::ClipboardItem>> {
    send_request(socket, &IpcRequest::RecentClipboard { limit }).await
}

pub async fn recent_windows(socket: &Path, limit: usize) -> Result<Vec<crate::model::WindowEvent>> {
    send_request(socket, &IpcRequest::RecentWindows { limit }).await
}

pub async fn get_clipboard_item(
    socket: &Path,
    id: &str,
) -> Result<Option<crate::model::ClipboardItem>> {
    send_request(socket, &IpcRequest::GetClipboardItem { id: id.to_string() }).await
}

pub async fn get_clipboard_image_bytes(socket: &Path, id: &str) -> Result<Option<String>> {
    send_request(
        socket,
        &IpcRequest::GetClipboardImageBytes { id: id.to_string() },
    )
    .await
}

pub async fn search_context(
    socket: &Path,
    query: &str,
    source_type: crate::model::SourceType,
    since_minutes: u64,
    content_type: Option<String>,
) -> Result<Vec<crate::model::SearchHit>> {
    send_request(
        socket,
        &IpcRequest::SearchContext {
            query: query.to_string(),
            source_type,
            since_minutes,
            content_type,
        },
    )
    .await
}

pub async fn now(socket: &Path) -> Result<serde_json::Value> {
    send_request(socket, &IpcRequest::Now).await
}
