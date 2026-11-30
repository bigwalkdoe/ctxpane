use crate::model::Scratchpad;
use crate::store::sqlite::SqliteStore;
use anyhow::Result;
use chrono::{Duration, Utc};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc as std_mpsc;

pub struct ScratchpadManager {
    dir: PathBuf,
    auto_expire_hours: u64,
    delete_files_on_expiry: bool,
}

impl ScratchpadManager {
    pub fn new(dir: impl Into<PathBuf>, auto_expire_hours: u64) -> Self {
        Self {
            dir: dir.into(),
            auto_expire_hours,
            delete_files_on_expiry: false,
        }
    }

    pub fn with_delete_files_on_expiry(mut self, delete: bool) -> Self {
        self.delete_files_on_expiry = delete;
        self
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn ensure_dir(&self) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }

    pub fn sync_once(&self, store: &SqliteStore) -> Result<()> {
        self.ensure_dir()?;
        for entry in std::fs::read_dir(&self.dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("md") {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if !is_valid_pad_name(name) {
                continue;
            }
            let content = std::fs::read_to_string(&path)?;
            let updated_at = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .map(chrono::DateTime::<Utc>::from)
                .unwrap_or_else(Utc::now);
            let pad = Scratchpad {
                name: name.to_string(),
                path: path.to_string_lossy().to_string(),
                content,
                updated_at,
            };
            store.upsert_scratchpad(&pad)?;
        }
        self.apply_expiry(store)?;
        Ok(())
    }

    pub fn apply_expiry(&self, store: &SqliteStore) -> Result<()> {
        let cutoff = Utc::now() - Duration::hours(self.auto_expire_hours as i64);
        let pads = store.list_scratchpads()?;
        for pad in pads {
            if pad.updated_at < cutoff {
                store.delete_scratchpad(&pad.name)?;
                if self.delete_files_on_expiry {
                    let path = PathBuf::from(&pad.path);
                    if path.exists() {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
        }
        Ok(())
    }

    /// Watch the scratchpad directory and sync on changes. Blocks until the channel closes.
    pub fn watch_blocking(&self, store: &SqliteStore) -> Result<()> {
        self.ensure_dir()?;
        let (tx, rx) = std_mpsc::channel::<notify::Result<notify::Event>>();
        let mut watcher: RecommendedWatcher = notify::recommended_watcher(tx)?;
        watcher.watch(&self.dir, RecursiveMode::NonRecursive)?;
        self.sync_once(store)?;
        for res in rx {
            let Ok(event) = res else { continue };
            if matches!(
                event.kind,
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
            ) {
                let _ = self.sync_once(store);
            }
        }
        Ok(())
    }
}

pub fn is_valid_pad_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::sqlite::SqliteStore;
    use std::fs;

    #[test]
    fn apply_expiry_deletes_store_entry() {
        let dir = tempfile::tempdir().unwrap();
        let store = SqliteStore::open_memory().unwrap();
        let path = dir.path().join("old.md");
        fs::write(&path, "content").unwrap();
        // Force mtime to the past
        let pad = Scratchpad {
            name: "old".to_string(),
            path: path.to_string_lossy().to_string(),
            content: "content".to_string(),
            updated_at: chrono::Utc::now() - chrono::Duration::hours(48),
        };
        store.upsert_scratchpad(&pad).unwrap();
        let mgr = ScratchpadManager::new(dir.path(), 1);
        mgr.apply_expiry(&store).unwrap();
        assert!(store.list_scratchpads().unwrap().is_empty());
    }

    #[test]
    fn apply_expiry_deletes_file_when_configured() {
        let dir = tempfile::tempdir().unwrap();
        let store = SqliteStore::open_memory().unwrap();
        let path = dir.path().join("old.md");
        fs::write(&path, "content").unwrap();
        let pad = Scratchpad {
            name: "old".to_string(),
            path: path.to_string_lossy().to_string(),
            content: "content".to_string(),
            updated_at: chrono::Utc::now() - chrono::Duration::hours(48),
        };
        store.upsert_scratchpad(&pad).unwrap();
        let mgr = ScratchpadManager::new(dir.path(), 1).with_delete_files_on_expiry(true);
        mgr.apply_expiry(&store).unwrap();
        assert!(!path.exists(), "file should be deleted when configured");
    }

    #[test]
    fn apply_expiry_keeps_file_by_default() {
        let dir = tempfile::tempdir().unwrap();
        let store = SqliteStore::open_memory().unwrap();
        let path = dir.path().join("old.md");
        fs::write(&path, "content").unwrap();
        let pad = Scratchpad {
            name: "old".to_string(),
            path: path.to_string_lossy().to_string(),
            content: "content".to_string(),
            updated_at: chrono::Utc::now() - chrono::Duration::hours(48),
        };
        store.upsert_scratchpad(&pad).unwrap();
        let mgr = ScratchpadManager::new(dir.path(), 1);
        mgr.apply_expiry(&store).unwrap();
        assert!(path.exists(), "file should remain by default");
    }
}
