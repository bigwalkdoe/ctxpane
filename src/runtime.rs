use std::path::{Path, PathBuf};

pub fn config_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "clipwake").map(|d| d.config_dir().to_path_buf())
}

pub fn default_config_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("config.toml"))
}

pub fn data_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "clipwake").map(|d| d.data_dir().to_path_buf())
}

pub fn runtime_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            directories::BaseDirs::new().and_then(|b| b.runtime_dir().map(|p| p.to_path_buf()))
        })
}

pub fn socket_path() -> Option<PathBuf> {
    runtime_dir().map(|d| d.join("clipwake.sock"))
}

pub fn expand_tilde(path: &str) -> PathBuf {
    if let Some(stripped) = path.strip_prefix("~/")
        && let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf())
    {
        return home.join(stripped);
    }
    PathBuf::from(path)
}

pub fn scratchpad_dir(cfg: &crate::config::Config) -> PathBuf {
    expand_tilde(&cfg.scratchpad.directory)
}

pub fn ensure_dir(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)
}
