use crate::daemon::DaemonState;
use crate::ipc::{ErrResponse, IpcRequest, OkResponse};
use anyhow::Result;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;

pub async fn serve<F>(state: Arc<DaemonState>, socket: &Path, shutdown: F) -> Result<()>
where
    F: std::future::Future<Output = std::result::Result<(), std::io::Error>> + Send,
{
    let listener = UnixListener::bind(socket)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o600))?;
    }

    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            accept = listener.accept() => {
                let (stream, _) = accept?;
                let state = state.clone();
                tokio::spawn(async move {
                    let _ = handle_conn(state, stream).await;
                });
            }
        }
    }
    let _ = std::fs::remove_file(socket);
    Ok(())
}

async fn handle_conn(state: Arc<DaemonState>, stream: tokio::net::UnixStream) -> Result<()> {
    let (read, mut write) = stream.into_split();
    let mut reader = BufReader::new(read);
    let mut line = String::new();
    if reader.read_line(&mut line).await? == 0 {
        return Ok(());
    }
    let response = dispatch(&state, &line).await;
    let mut out = serde_json::to_string(&response)?;
    out.push('\n');
    write.write_all(out.as_bytes()).await?;
    write.shutdown().await?;
    Ok(())
}

async fn dispatch(state: &Arc<DaemonState>, line: &str) -> serde_json::Value {
    let req: IpcRequest = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => return err(format!("invalid request: {e}")),
    };

    match req {
        IpcRequest::Status => ok(state.status()),
        IpcRequest::Clear { scope } => match state.clear(scope) {
            Ok(()) => ok(serde_json::json!({"cleared": true})),
            Err(e) => err(e.to_string()),
        },
        IpcRequest::RecentClipboard { limit } => match state.store.recent_clipboard(limit) {
            Ok(items) => ok(items),
            Err(e) => err(e.to_string()),
        },
        IpcRequest::RecentWindows { limit } => match state.store.recent_windows(limit) {
            Ok(items) => ok(items),
            Err(e) => err(e.to_string()),
        },
        IpcRequest::GetClipboardItem { id } => match state.store.get_clipboard(&id) {
            Ok(item) => ok(item),
            Err(e) => err(e.to_string()),
        },
        IpcRequest::SearchContext {
            query,
            source_type,
            since_minutes,
        } => match state.store.search(&query, source_type, since_minutes) {
            Ok(hits) => ok(hits),
            Err(e) => err(e.to_string()),
        },
        IpcRequest::WriteScratchpad { name, content } => {
            if !crate::scratchpad::is_valid_pad_name(&name) {
                return err("invalid scratchpad name".to_string());
            }
            let dir = std::path::PathBuf::from(&state.config.scratchpad.directory);
            let dir = expand_home(dir);
            if let Err(e) = std::fs::create_dir_all(&dir) {
                return err(e.to_string());
            }
            let path = dir.join(format!("{name}.md"));
            if let Err(e) = std::fs::write(&path, content.as_bytes()) {
                return err(e.to_string());
            }
            let pad = crate::model::Scratchpad {
                name: name.clone(),
                path: path.to_string_lossy().to_string(),
                content,
                updated_at: chrono::Utc::now(),
            };
            match state.store.upsert_scratchpad(&pad) {
                Ok(()) => ok(serde_json::json!({"name": name})),
                Err(e) => err(e.to_string()),
            }
        }
        IpcRequest::GetScratchpad { name } => {
            if !crate::scratchpad::is_valid_pad_name(&name) {
                return err("invalid scratchpad name".to_string());
            }
            match state.store.get_scratchpad(&name) {
                Ok(pad) => ok(pad),
                Err(e) => err(e.to_string()),
            }
        }
        IpcRequest::ListScratchpads => match state.store.list_scratchpads() {
            Ok(pads) => ok(pads),
            Err(e) => err(e.to_string()),
        },
        IpcRequest::Now => ok(serde_json::json!({
            "now": chrono::Utc::now().to_rfc3339(),
            "status": state.status(),
        })),
        IpcRequest::InjectTestClipboard {
            source_app,
            window_title,
            content,
        } => {
            if std::env::var("CLIPWAKE_ALLOW_TEST_INJECT").as_deref() != Ok("1") {
                return err("test injection disabled; set CLIPWAKE_ALLOW_TEST_INJECT=1".to_string());
            }
            let ev = crate::model::ClipboardEvent::text(&source_app, &window_title, &content);
            state.ingest_event(crate::adapters::AdapterEvent::Clipboard(ev));
            ok(serde_json::json!({"injected": true}))
        }
        IpcRequest::Unknown => err("unknown command".to_string()),
    }
}

fn expand_home(p: std::path::PathBuf) -> std::path::PathBuf {
    let s = p.to_string_lossy().to_string();
    if let Some(stripped) = s.strip_prefix("~/") {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        return std::path::PathBuf::from(home).join(stripped);
    }
    p
}

fn ok<T: serde::Serialize>(data: T) -> serde_json::Value {
    serde_json::to_value(OkResponse { ok: true, data }).unwrap_or_else(|e| err(e.to_string()))
}

fn err(msg: String) -> serde_json::Value {
    serde_json::to_value(ErrResponse {
        ok: false,
        error: msg,
    })
    .unwrap_or_else(|_| serde_json::json!({"ok": false, "error": "serialization error"}))
}
