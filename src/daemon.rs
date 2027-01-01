use crate::adapters::{self, AdapterEvent};
use crate::config::Config;
use crate::image_cache;
use crate::model::{AdapterCapabilities, ClearScope, ClipboardItem, WindowEvent};
use crate::privacy::PrivacyPipeline;
use crate::store::sqlite::SqliteStore;
use anyhow::Result;
use base64::Engine as _;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct DaemonState {
    pub store: SqliteStore,
    pub config: Config,
    pub backend: String,
    pub capabilities: Mutex<AdapterCapabilities>,
    pub current_window: Mutex<Option<WindowEvent>>,
    pub latest_clipboard: Mutex<Option<ClipboardItem>>,
    pub image_cache: Mutex<HashMap<String, (Vec<u8>, Instant)>>,
    pub current_session_id: Mutex<Option<String>>,
    pub last_event_at: Mutex<Option<chrono::DateTime<chrono::Utc>>>,
    pub paused_until: Mutex<Option<chrono::DateTime<chrono::Utc>>>,
}

impl DaemonState {
    pub fn new(config: Config, store: SqliteStore) -> Self {
        let backend = adapters::select_backend();
        let capabilities = adapters::default_linux_capabilities(&backend);
        Self {
            store,
            config,
            backend,
            capabilities: Mutex::new(capabilities),
            current_window: Mutex::new(None),
            latest_clipboard: Mutex::new(None),
            image_cache: Mutex::new(HashMap::new()),
            current_session_id: Mutex::new(None),
            last_event_at: Mutex::new(None),
            paused_until: Mutex::new(None),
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

    pub fn pause(&self, seconds: u64) {
        *self.paused_until.lock().unwrap() =
            Some(chrono::Utc::now() + chrono::Duration::seconds(seconds as i64));
    }

    pub fn cached_image_base64(&self, id: &str) -> Option<String> {
        let mut cache = self.image_cache.lock().unwrap();
        if let Some((bytes, when)) = cache.get(id) {
            if when.elapsed() <= image_cache::TTL {
                return Some(base64::engine::general_purpose::STANDARD.encode(bytes));
            }
            cache.remove(id);
        }
        None
    }

    /// Reclaim expired and over-cap image entries. Called from the eviction tick.
    pub fn evict_image_cache(&self) {
        let cfg = &self.config.image_cache;
        let mut cache = self.image_cache.lock().unwrap();
        image_cache::evict(&mut cache, Instant::now(), cfg.max_entries, cfg.max_bytes);
    }

    fn current_session(&self) -> String {
        let now = chrono::Utc::now();
        let mut last = self.last_event_at.lock().unwrap();
        let mut sid = self.current_session_id.lock().unwrap();
        if last.map(|t| (now - t).num_seconds() > 300).unwrap_or(true) {
            *sid = Some(ulid::Ulid::new().to_string());
        }
        *last = Some(now);
        sid.clone().unwrap()
    }

    pub fn ingest_event(&self, event: AdapterEvent) {
        // Honor pause.
        if let Some(until) = *self.paused_until.lock().unwrap()
            && chrono::Utc::now() < until
        {
            return;
        }
        let session_id = self.current_session();
        match event {
            AdapterEvent::Clipboard(ev) => {
                // Honor concealed clipboard markers.
                if ev.concealed {
                    return;
                }
                // Sanitize HTML payloads to plain text.
                let mut ev = ev;
                if ev.mime_type == "text/html"
                    && let Some(c) = ev.content.clone()
                {
                    let re_br = regex::Regex::new(r"(?i)<br\s*/?>").unwrap();
                    let s = re_br.replace_all(&c, "\n").to_string();
                    let re_block = regex::Regex::new(r"(?i)</(p|div|li|h[1-6])>").unwrap();
                    let s = re_block.replace_all(&s, "\n").to_string();
                    let re = regex::Regex::new(r"<[^>]+>").unwrap();
                    let s = re.replace_all(&s, "").to_string();
                    // basic entity decode
                    let s = s
                        .replace("&amp;", "&")
                        .replace("&lt;", "<")
                        .replace("&gt;", ">")
                        .replace("&quot;", "\"")
                        .replace("&#39;", "'");
                    ev.content = Some(s);
                    ev.mime_type = "text/plain".to_string();
                }
                let pipeline = PrivacyPipeline::new(&self.config);
                match pipeline.evaluate_clipboard(&ev) {
                    crate::privacy::PrivacyDecision::Allow(text)
                    | crate::privacy::PrivacyDecision::Redact(text) => {
                        let mut item =
                            ClipboardItem::new_text(&ev.source_app, &ev.window_title, &text);
                        item.mime_type = ev.mime_type.clone();
                        item.session_id = Some(session_id.clone());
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
                        if ev.mime_type.starts_with("image/")
                            && let Some(text) = ev.content.clone()
                            && let Ok(bytes) =
                                base64::engine::general_purpose::STANDARD.decode(text.trim())
                        {
                            self.image_cache
                                .lock()
                                .unwrap()
                                .insert(item.id.clone(), (bytes, Instant::now()));
                        }
                        *self.latest_clipboard.lock().unwrap() = Some(item);
                    }
                    crate::privacy::PrivacyDecision::Drop(_) => {}
                }
            }
            AdapterEvent::Focus(fev) => {
                let now = chrono::Utc::now();
                // finalize duration of the previously focused window
                if let Some(prev) = self.current_window.lock().unwrap().clone() {
                    let dur = (now - prev.focused_at).num_seconds().max(0);
                    let _ = self.store.update_window_duration(&prev.id, dur);
                }
                let title = sanitize_window_title(&fev.window_title);
                let we = WindowEvent {
                    id: ulid::Ulid::new().to_string(),
                    focused_at: now,
                    duration_sec: 0,
                    app_name: fev.app_name,
                    app_id: fev.app_id,
                    window_title: title,
                    session_id: Some(session_id.clone()),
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
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            let mut term = signal(SignalKind::terminate())?;
            self.run_with_shutdown(async move {
                tokio::select! {
                    r = tokio::signal::ctrl_c() => r,
                    _ = term.recv() => Ok(()),
                }
            })
            .await
        }
        #[cfg(not(unix))]
        {
            self.run_with_shutdown(tokio::signal::ctrl_c()).await
        }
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
        let hypr = std::process::Command::new("which")
            .arg("hyprctl")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        let sway = std::process::Command::new("which")
            .arg("swaymsg")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        let kde = std::process::Command::new("which")
            .arg("qdbus-qt6")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        tracing::info!(
            hyprctl = hypr,
            swaymsg = sway,
            qdbus_qt6 = kde,
            "compositor tools detected"
        );
        let state = self.state.clone();
        let interval_secs = state.config.storage.eviction_interval_seconds.max(1);
        let _evict = tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(interval_secs));
            loop {
                interval.tick().await;
                let _ = state
                    .store
                    .enforce_retention(chrono::Utc::now(), &state.config);
                state.evict_image_cache();
            }
        });
        // Best-effort clipboard polling capture (Linux). Mutter does not implement
        // wlr-data-control, so `wl-paste --watch` is unavailable and polling is the
        // only option. Each invocation creates a short-lived Wayland window, so the
        // interval is configurable and capture can be disabled entirely.
        #[cfg(target_os = "linux")]
        {
            let state2 = self.state.clone();
            let clipboard_enabled = self.state.config.capture.clipboard;
            let poll_secs = self
                .state
                .config
                .capture
                .clipboard_poll_interval_seconds
                .max(1);
            let _clip = tokio::spawn(async move {
                if !clipboard_enabled {
                    return;
                }
                let mut last = String::new();
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(poll_secs));
                loop {
                    interval.tick().await;
                    // primary selection (middle-click) support
                    let out_primary = tokio::process::Command::new("wl-paste")
                        .args(["--primary", "--no-newline"])
                        .output()
                        .await;
                    let primary_text = out_primary
                        .ok()
                        .filter(|o| o.status.success())
                        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                        .unwrap_or_default();
                    if !primary_text.is_empty() && primary_text != last {
                        last = primary_text.clone();
                        let mut ev = crate::model::ClipboardEvent::text(
                            "clipboard-primary",
                            "",
                            &primary_text,
                        );
                        let (cur_app, cur_title) = {
                            let w = state2.current_window.lock().unwrap();
                            w.as_ref()
                                .map(|w| (w.app_id.clone(), w.window_title.clone()))
                                .unwrap_or_default()
                        };
                        ev.incognito = crate::privacy::detect_incognito(&cur_app, &cur_title);
                        if let Some(types) = crate::adapters::linux_wayland::list_clipboard_types_primary() {
                            ev.concealed =
                                crate::adapters::linux_wayland::clipboard_types_include_concealed(&types);
                        }
                        state2.ingest_event(crate::adapters::AdapterEvent::Clipboard(ev));
                    }
                    let out = tokio::process::Command::new("wl-paste")
                        .arg("--no-newline")
                        .output()
                        .await;
                    let text = if let Ok(o) = out {
                        if o.status.success() {
                            String::from_utf8_lossy(&o.stdout).to_string()
                        } else {
                            let o2 = tokio::process::Command::new("xclip")
                                .args(["-o", "-selection", "clipboard"])
                                .output()
                                .await;
                            o2.ok()
                                .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                                .unwrap_or_default()
                        }
                    } else {
                        String::new()
                    };
                    if !text.is_empty() && text != last {
                        last = text.clone();
                        let mut ev = crate::model::ClipboardEvent::text("clipboard", "", &text);
                        let (cur_app, cur_title) = {
                            let w = state2.current_window.lock().unwrap();
                            w.as_ref()
                                .map(|w| (w.app_id.clone(), w.window_title.clone()))
                                .unwrap_or_default()
                        };
                        ev.incognito = crate::privacy::detect_incognito(&cur_app, &cur_title);
                        if let Some(types) = crate::adapters::linux_wayland::list_clipboard_types() {
                            ev.concealed =
                                crate::adapters::linux_wayland::clipboard_types_include_concealed(&types);
                        }
                        state2.ingest_event(crate::adapters::AdapterEvent::Clipboard(ev));
                    }
                }
            });
        }
        #[cfg(target_os = "macos")]
        {
            let state2 = self.state.clone();
            let clipboard_enabled = self.state.config.capture.clipboard;
            let poll_secs = self
                .state
                .config
                .capture
                .clipboard_poll_interval_seconds
                .max(1);
            let _clip = tokio::spawn(async move {
                if !clipboard_enabled {
                    return;
                }
                let mut last = String::new();
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(poll_secs));
                loop {
                    interval.tick().await;
                    if let Some(text) = crate::adapters::macos::capture_clipboard_macos() {
                        if !text.is_empty() && text != last {
                            last = text.clone();
                            let mut ev = crate::model::ClipboardEvent::text("clipboard", "", &text);
                            let (cur_app, cur_title) = {
                                let w = state2.current_window.lock().unwrap();
                                w.as_ref()
                                    .map(|w| (w.app_id.clone(), w.window_title.clone()))
                                    .unwrap_or_default()
                            };
                            ev.incognito = crate::privacy::detect_incognito(&cur_app, &cur_title);
                            state2.ingest_event(crate::adapters::AdapterEvent::Clipboard(ev));
                        }
                    }
                }
            });
        }
        #[cfg(target_os = "windows")]
        {
            let state2 = self.state.clone();
            let clipboard_enabled = self.state.config.capture.clipboard;
            let poll_secs = self
                .state
                .config
                .capture
                .clipboard_poll_interval_seconds
                .max(1);
            let _clip = tokio::spawn(async move {
                if !clipboard_enabled {
                    return;
                }
                let mut last = String::new();
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(poll_secs));
                loop {
                    interval.tick().await;
                    if let Some(text) = crate::adapters::windows::capture_clipboard_windows() {
                        if !text.is_empty() && text != last {
                            last = text.clone();
                            let mut ev = crate::model::ClipboardEvent::text("clipboard", "", &text);
                            let (cur_app, cur_title) = {
                                let w = state2.current_window.lock().unwrap();
                                w.as_ref()
                                    .map(|w| (w.app_id.clone(), w.window_title.clone()))
                                    .unwrap_or_default()
                            };
                            ev.incognito = crate::privacy::detect_incognito(&cur_app, &cur_title);
                            state2.ingest_event(crate::adapters::AdapterEvent::Clipboard(ev));
                        }
                    }
                }
            });
        }
        let backend = self.state.backend.clone();
        if backend == "kde-plasma" {
            // KDE focus polling: prefer kdotool (KWin), fall back to qdbus
            // queryWindowInfo. Best-effort; emits each window once after
            // min_focus_duration_ms and ignores shorter-lived windows.
            let state3 = self.state.clone();
            let min_hold = Duration::from_millis(self.state.config.window_tracker.min_focus_duration_ms);
            let _focus = tokio::spawn(async move {
                let mut last_emitted = String::new();
                let mut current_key = String::new();
                let mut current_since = Instant::now();
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));
                loop {
                    interval.tick().await;
                    let kdotool_result = if crate::adapters::linux_kde_focus::kdotool_available() {
                        crate::adapters::linux_kde_focus::active_window_kdotool()
                    } else {
                        None
                    };
                    let qdbus_result = {
                        let out = tokio::process::Command::new("qdbus-qt6")
                            .args(["org.kde.KWin", "/KWin", "queryWindowInfo"])
                            .output()
                            .await;
                        match out {
                            Ok(o) if o.status.success() => {
                                let text = String::from_utf8_lossy(&o.stdout).to_string();
                                let mut app = String::new();
                                let mut title = String::new();
                                for line in text.lines() {
                                    if let Some(v) = line.strip_prefix("resourceClass:") {
                                        app = v.trim().to_string();
                                    }
                                    if let Some(v) = line.strip_prefix("caption:") {
                                        title = v.trim().to_string();
                                    }
                                }
                                if app.is_empty() {
                                    None
                                } else {
                                    Some(crate::adapters::FocusEvent {
                                        app_id: app.clone(),
                                        app_name: app,
                                        window_title: title,
                                    })
                                }
                            }
                            _ => None,
                        }
                    };
                    let Some(ev) = crate::adapters::linux_kde_focus::select_focus(kdotool_result, qdbus_result)
                    else {
                        continue;
                    };
                    let key = format!("{}|{}", ev.app_id, ev.window_title);
                    if key == last_emitted {
                        continue;
                    }
                    if key != current_key {
                        current_key = key.clone();
                        current_since = Instant::now();
                    }
                    if current_since.elapsed() >= min_hold {
                        last_emitted = key;
                        state3.ingest_event(crate::adapters::AdapterEvent::Focus(ev));
                    }
                }
            });
        } else if backend == "wlroots" {
            // wlroots focus polling via compositor CLI (best-effort).
            let state3 = self.state.clone();
            let _focus = tokio::spawn(async move {
                let mut last = String::new();
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));
                loop {
                    interval.tick().await;
                    let compositor = crate::adapters::wlroots::detect_compositor();
                    if let Some(c) = compositor
                        && let Some(ev) = crate::adapters::wlroots::capture_focus(c)
                    {
                        let key = format!("{}|{}", ev.app_id, ev.window_title);
                        if key != last {
                            last = key;
                            state3.ingest_event(crate::adapters::AdapterEvent::Focus(ev));
                        }
                    }
                }
            });
        } else if backend == "x11-generic" {
            // X11 focus polling via xprop (best-effort).
            let state3 = self.state.clone();
            let _focus = tokio::spawn(async move {
                let mut last = String::new();
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));
                loop {
                    interval.tick().await;
                    if let Some(ev) = crate::adapters::linux_x11::capture_focus_x11() {
                        let key = format!("{}|{}", ev.app_id, ev.window_title);
                        if key != last {
                            last = key;
                            state3.ingest_event(crate::adapters::AdapterEvent::Focus(ev));
                        }
                    }
                }
            });
        }
        #[cfg(target_os = "macos")]
        if backend == "macos" {
            let state3 = self.state.clone();
            let _focus = tokio::spawn(async move {
                let mut last = String::new();
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));
                loop {
                    interval.tick().await;
                    if let Some(ev) = crate::adapters::macos::capture_focus_macos() {
                        let key = format!("{}|{}", ev.app_id, ev.window_title);
                        if key != last {
                            last = key;
                            state3.ingest_event(crate::adapters::AdapterEvent::Focus(ev));
                        }
                    }
                }
            });
        }
        #[cfg(target_os = "windows")]
        if backend == "windows" {
            let state3 = self.state.clone();
            let _focus = tokio::spawn(async move {
                let mut last = String::new();
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));
                loop {
                    interval.tick().await;
                    if let Some(ev) = crate::adapters::windows::capture_focus_windows() {
                        let key = format!("{}|{}", ev.app_id, ev.window_title);
                        if key != last {
                            last = key;
                            state3.ingest_event(crate::adapters::AdapterEvent::Focus(ev));
                        }
                    }
                }
            });
        }
        // wlroots focus polling (best-effort: hyprctl or swaymsg).
        let state4 = self.state.clone();
        let _wlroots = tokio::spawn(async move {
            let mut last = String::new();
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));
            loop {
                interval.tick().await;
                let out = if let Ok(o) = tokio::process::Command::new("hyprctl")
                    .args(["activewindow", "-j"])
                    .output()
                    .await
                {
                    if o.status.success() {
                        String::from_utf8_lossy(&o.stdout).to_string()
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                };
                if !out.is_empty() {
                    // crude parse: extract class/title substrings
                    let app = out
                        .split("\"class\"")
                        .nth(1)
                        .and_then(|s| s.split('"').nth(1))
                        .unwrap_or("")
                        .to_string();
                    let title = out
                        .split("\"title\"")
                        .nth(1)
                        .and_then(|s| s.split('"').nth(1))
                        .unwrap_or("")
                        .to_string();
                    let key = format!("{}|{}", app, title);
                    if !app.is_empty() && key != last {
                        last = key;
                        let ev = crate::adapters::FocusEvent {
                            app_id: app.clone(),
                            app_name: app,
                            window_title: title,
                        };
                        state4.ingest_event(crate::adapters::AdapterEvent::Focus(ev));
                    }
                }
            }
        });
        // GNOME focus polling (best-effort via gdbus; no-op if GNOME Shell absent).
        let state5 = self.state.clone();
        let _gnome = tokio::spawn(async move {
            let mut last = String::new();
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));
            loop {
                interval.tick().await;
                let out = tokio::process::Command::new("gdbus")
                    .args(["call", "--session", "--dest", "org.gnome.Shell", "--object-path", "/org/gnome/Shell", "--method", "org.gnome.Shell.Eval", "global.display.focus_window ? (global.display.focus_window.get_wm_class() + '|' + global.display.focus_window.get_title()) : ''"])
                    .output()
                    .await;
                if let Ok(o) = out
                    && o.status.success()
                {
                    let text = String::from_utf8_lossy(&o.stdout).to_string();
                    // parse "'app|title'" style
                    let inner = text
                        .trim()
                        .trim_matches(|c| c == '\'' || c == '(' || c == ')');
                    let parts: Vec<&str> = inner.splitn(2, '|').collect();
                    if parts.len() == 2 && !parts[0].is_empty() {
                        let app = parts[0].to_string();
                        let title = parts[1].to_string();
                        let key = format!("{}|{}", app, title);
                        if key != last {
                            last = key;
                            let ev = crate::adapters::FocusEvent {
                                app_id: app.clone(),
                                app_name: app,
                                window_title: title,
                            };
                            state5.ingest_event(crate::adapters::AdapterEvent::Focus(ev));
                        }
                    }
                }
            }
        });
        crate::ipc::server::serve(self.state.clone(), &self.socket, shutdown).await
    }
}

pub fn default_socket_path() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir).join("ctxpane.sock");
    }
    std::env::temp_dir().join("ctxpane.sock")
}

fn sanitize_window_title(title: &str) -> String {
    if title.contains("://")
        && let Some(idx) = title.find('?')
    {
        return title[..idx].to_string();
    }
    title.to_string()
}
