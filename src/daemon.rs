use crate::adapters::{self, AdapterEvent};
use crate::config::Config;
use crate::model::{AdapterCapabilities, ClearScope, ClipboardItem, WindowEvent};
use crate::privacy::PrivacyPipeline;
use crate::store::sqlite::SqliteStore;
use anyhow::Result;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct DaemonState {
    pub store: SqliteStore,
    pub config: Config,
    pub capabilities: Mutex<AdapterCapabilities>,
    pub current_window: Mutex<Option<WindowEvent>>,
    pub latest_clipboard: Mutex<Option<ClipboardItem>>,
}

impl DaemonState {
    pub fn new(config: Config, store: SqliteStore) -> Self {
        let env = current_env_pairs();
        let env_refs: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let backend = adapters::select_linux_backend(&env_refs);
        let capabilities = adapters::default_linux_capabilities(&backend);
        Self {
            store,
            config,
            capabilities: Mutex::new(capabilities),
            current_window: Mutex::new(None),
            latest_clipboard: Mutex::new(None),
        }
    }

    pub fn status(&self) -> crate::ipc::StatusResponse {
        let store = self.store.stats().unwrap_or_default();
        let capabilities = self.capabilities.lock().unwrap().clone();
        let current_window = self.current_window.lock().unwrap().clone();
        let latest_clipboard = self.latest_clipboard.lock().unwrap().clone();
        crate::ipc::StatusResponse {
            store,
            capabilities,
            current_window,
            latest_clipboard,
        }
    }

    pub fn clear(&self, scope: ClearScope) -> Result<()> {
        self.store.clear(scope)?;
        if matches!(scope, ClearScope::All | ClearScope::Clipboard) {
            *self.latest_clipboard.lock().unwrap() = None;
        }
        if matches!(scope, ClearScope::All | ClearScope::Windows) {
            *self.current_window.lock().unwrap() = None;
        }
        Ok(())
    }

    pub fn ingest_event(&self, event: AdapterEvent) {
        match event {
            AdapterEvent::Clipboard(ev) => {
                let pipeline = PrivacyPipeline::new(&self.config);
                match pipeline.evaluate_clipboard(&ev) {
                    crate::privacy::PrivacyDecision::Allow(text)
                    | crate::privacy::PrivacyDecision::Redact(text) => {
                        let mut item =
                            ClipboardItem::new_text(&ev.source_app, &ev.window_title, &text);
                        item.mime_type = ev.mime_type;
                        if crate::privacy::dedupe::exceeds_max_item_bytes(
                            &text,
                            self.config.storage.max_item_bytes,
                        ) {
                            return;
                        }
                        let _ = self.store.insert_clipboard(&item);
                        let _ = self
                            .store
                            .enforce_retention(chrono::Utc::now(), &self.config);
                        *self.latest_clipboard.lock().unwrap() = Some(item);
                    }
                    crate::privacy::PrivacyDecision::Drop(_) => {}
                }
            }
            AdapterEvent::Focus(fev) => {
                let we = WindowEvent {
                    id: ulid::Ulid::new().to_string(),
                    focused_at: chrono::Utc::now(),
                    duration_sec: 0,
                    app_name: fev.app_name,
                    app_id: fev.app_id,
                    window_title: fev.window_title,
                };
                let _ = self.store.insert_window_event(&we);
                let _ = self
                    .store
                    .enforce_retention(chrono::Utc::now(), &self.config);
                *self.current_window.lock().unwrap() = Some(we);
            }
        }
    }
}

pub struct Daemon {
    pub state: Arc<DaemonState>,
    pub socket: PathBuf,
}

impl Daemon {
    pub fn new(config: Config, store: SqliteStore, socket: PathBuf) -> Self {
        Self {
            state: Arc::new(DaemonState::new(config, store)),
            socket,
        }
    }

    pub async fn run(&self) -> Result<()> {
        self.run_with_shutdown(tokio::signal::ctrl_c()).await
    }

    pub async fn run_with_shutdown<F>(&self, shutdown: F) -> Result<()>
    where
        F: std::future::Future<Output = std::result::Result<(), std::io::Error>> + Send,
    {
        if let Some(parent) = self.socket.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if self.socket.exists() {
            let _ = std::fs::remove_file(&self.socket);
        }
        crate::ipc::server::serve(self.state.clone(), &self.socket, shutdown).await
    }
}

pub fn default_socket_path() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir).join("clipwake.sock");
    }
    std::env::temp_dir().join("clipwake.sock")
}

fn current_env_pairs() -> Vec<(&'static str, String)> {
    [
        "XDG_CURRENT_DESKTOP",
        "KDE_SESSION_VERSION",
        "KDE_FULL_SESSION",
        "PLASMA_SESSION",
        "XDG_SESSION_TYPE",
    ]
    .into_iter()
    .filter_map(|k| std::env::var(k).ok().map(|v| (k, v)))
    .collect()
}
