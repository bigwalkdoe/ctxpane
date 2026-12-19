use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "ctxpane",
    version,
    about = "CtxPane - local context daemon for MCP clients"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Start the background indexing daemon
    Daemon {
        /// Keep all data in memory only (no disk writes)
        #[arg(long)]
        ephemeral: bool,
    },
    /// Run the stdio MCP bridge connected to the local daemon store
    Mcp,
    /// Print active store stats and current context summary
    Status,
    /// Report detected tools and capabilities
    Doctor,
    /// Pause indexing for a duration
    Pause {
        /// Duration in minutes
        #[arg(default_value = "15")]
        minutes: u64,
    },
    /// Live TUI inspector
    Top,
    /// Scratchpad commands
    Pad(PadArgs),
    /// Purge stored context
    Clear(ClearArgs),
    /// Print MCP host configuration snippet
    McpConfig {
        /// Host: opencode, claude, or cursor
        host: String,
    },
    /// Manage systemd user service
    Service {
        #[command(subcommand)]
        command: ServiceCommand,
    },
}

#[derive(Debug, clap::Subcommand)]
pub enum ServiceCommand {
    /// Install and enable systemd user unit
    Install,
    /// Uninstall systemd user unit
    Uninstall,
}

#[derive(Debug, Args)]
pub struct PadArgs {
    #[command(subcommand)]
    pub command: PadCommand,
}

#[derive(Debug, Subcommand)]
pub enum PadCommand {
    /// Read stdin and write/replace a named scratchpad
    Push {
        /// Scratchpad name (alphanumeric and hyphens)
        name: String,
    },
    /// Print scratchpad content to stdout (for piping)
    Pop {
        /// Scratchpad name (alphanumeric and hyphens)
        name: String,
    },
    /// Pin a scratchpad so it survives TTL eviction
    Pin {
        /// Scratchpad name (alphanumeric and hyphens)
        name: String,
    },
}

#[derive(Debug, Args, Default)]
pub struct ClearArgs {
    /// Clear clipboard history
    #[arg(long)]
    pub clipboard: bool,
    /// Clear window focus trail
    #[arg(long)]
    pub windows: bool,
    /// Clear scratchpads
    #[arg(long)]
    pub scratchpads: bool,
}

pub async fn run(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Command::Daemon { ephemeral } => run_daemon(ephemeral).await,
        Command::Mcp => crate::mcp::run_stdio(socket_path()).await,
        Command::Status => run_status().await,
        Command::Doctor => run_doctor().await,
        Command::Pause { minutes } => {
            let socket = socket_path();
            crate::ipc::client::pause(&socket, minutes * 60).await?;
            println!("paused for {minutes} minutes");
            Ok(())
        }
        Command::Top => run_top().await,
        Command::Pad(PadArgs { command }) => match command {
            PadCommand::Push { name } => push_pad(&name),
            PadCommand::Pop { name } => pop_pad(&name),
            PadCommand::Pin { name } => pin_pad(&name),
        },
        Command::Clear(args) => run_clear(args).await,
        Command::McpConfig { host } => run_mcp_config(&host),
        Command::Service { command } => match command {
            ServiceCommand::Install => run_service_install(),
            ServiceCommand::Uninstall => run_service_uninstall(),
        },
    }
}

async fn run_daemon(ephemeral: bool) -> anyhow::Result<()> {
    let mut config = crate::config::Config::load(crate::runtime::default_config_path())?;
    if ephemeral {
        config.storage.mode = crate::config::StorageMode::Memory;
    }
    let socket = socket_path();
    let store = open_daemon_store(&config)?;
    let daemon = crate::daemon::Daemon::new(config, store, socket);
    daemon.run().await
}

async fn run_status() -> anyhow::Result<()> {
    let socket = socket_path();
    let resp = crate::ipc::client::status(&socket).await?;
    println!("backend: {}", resp.capabilities.backend);
    println!("clipboard: {}", resp.store.clipboard_count);
    println!("windows: {}", resp.store.window_count);
    println!("scratchpads: {}", resp.store.scratchpad_count);
    println!("memory_bytes: {}", resp.store.memory_bytes);
    if let Some(w) = resp.current_window {
        println!("current_window: {} - {}", w.app_name, w.window_title);
    }
    if let Some(c) = resp.latest_clipboard {
        let preview = c.content.as_deref().unwrap_or("[no content]");
        let preview = preview.chars().take(80).collect::<String>();
        println!("latest_clipboard: {} ({})", preview, c.mime_type);
    }
    Ok(())
}

async fn run_clear(args: ClearArgs) -> anyhow::Result<()> {
    let socket = socket_path();
    let scope = if args.clipboard {
        crate::model::ClearScope::Clipboard
    } else if args.windows {
        crate::model::ClearScope::Windows
    } else if args.scratchpads {
        crate::model::ClearScope::Scratchpads
    } else {
        crate::model::ClearScope::All
    };
    crate::ipc::client::clear(&socket, scope).await?;
    println!("cleared {:?}", scope);
    Ok(())
}

fn run_mcp_config(host: &str) -> anyhow::Result<()> {
    let snippet = match host.to_lowercase().as_str() {
        "opencode" => serde_json::json!({
            "mcp": { "servers": { "ctxpane": { "type": "stdio", "command": "ctxpane", "args": ["mcp"] } } }
        }),
        "claude" => serde_json::json!({
            "mcpServers": { "ctxpane": { "command": "ctxpane", "args": ["mcp"] } }
        }),
        "cursor" => serde_json::json!({
            "mcpServers": { "ctxpane": { "command": "ctxpane", "args": ["mcp"] } }
        }),
        other => anyhow::bail!("unknown host: {other} (opencode|claude|cursor)"),
    };
    println!("{}", serde_json::to_string_pretty(&snippet)?);
    Ok(())
}

fn run_service_install() -> anyhow::Result<()> {
    let dir = crate::runtime::config_dir().ok_or_else(|| anyhow::anyhow!("no config dir"))?;
    let unit_dir = dir.parent().unwrap().join("systemd").join("user");
    std::fs::create_dir_all(&unit_dir)?;
    let path = unit_dir.join("ctxpane.service");
    let content = "[Unit]\nDescription=CtxPane daemon\nAfter=graphical-session.target\n\n[Service]\nExecStart=ctxpane daemon\nRestart=on-failure\n\n[Install]\nWantedBy=default.target\n";
    std::fs::write(&path, content)?;
    println!("installed {}", path.display());
    Ok(())
}

fn run_service_uninstall() -> anyhow::Result<()> {
    let dir = crate::runtime::config_dir().ok_or_else(|| anyhow::anyhow!("no config dir"))?;
    let path = dir
        .parent()
        .unwrap()
        .join("systemd")
        .join("user")
        .join("ctxpane.service");
    if path.exists() {
        std::fs::remove_file(&path)?;
        println!("removed {}", path.display());
    } else {
        println!("not installed");
    }
    Ok(())
}

async fn run_top() -> anyhow::Result<()> {
    use crossterm::event::{self, Event, KeyCode};
    use crossterm::terminal::{
        EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
    };
    use ratatui::Terminal;
    use ratatui::backend::CrosstermBackend;
    use std::io::stdout;
    enable_raw_mode()?;
    let mut stdout = stdout();
    crossterm::execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    loop {
        let socket = socket_path();
        let status = crate::ipc::client::status(&socket).await.ok();
        terminal.draw(|f| {
            let text = format!(
                "CtxPane top\\nclipboard: {}\\nwindows: {}\\nscratchpads: {}",
                status
                    .as_ref()
                    .map(|s| s.store.clipboard_count)
                    .unwrap_or(0),
                status.as_ref().map(|s| s.store.window_count).unwrap_or(0),
                status
                    .as_ref()
                    .map(|s| s.store.scratchpad_count)
                    .unwrap_or(0),
            );
            let p = ratatui::widgets::Paragraph::new(text);
            f.render_widget(p, f.area());
        })?;
        if event::poll(std::time::Duration::from_millis(500))?
            && let Event::Key(k) = event::read()?
            && k.code == KeyCode::Char('q')
        {
            break;
        }
    }
    disable_raw_mode()?;
    crossterm::execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}

async fn run_doctor() -> anyhow::Result<()> {
    for tool in [
        "hyprctl",
        "swaymsg",
        "qdbus-qt6",
        "gdbus",
        "wl-paste",
        "xclip",
        "wl-copy",
    ] {
        let ok = std::process::Command::new("which")
            .arg(tool)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        println!("{}: {}", tool, if ok { "found" } else { "missing" });
    }
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    println!("XDG_CURRENT_DESKTOP: {}", desktop);
    println!("XDG_SESSION_TYPE: {}", session);
    Ok(())
}

fn socket_path() -> std::path::PathBuf {
    if let Ok(p) = std::env::var("CTXPANE_SOCKET") {
        return std::path::PathBuf::from(p);
    }
    crate::runtime::socket_path().unwrap_or_else(crate::daemon::default_socket_path)
}

fn open_daemon_store(
    config: &crate::config::Config,
) -> anyhow::Result<crate::store::sqlite::SqliteStore> {
    match config.storage.mode {
        crate::config::StorageMode::Memory => crate::store::sqlite::SqliteStore::open_memory(),
        crate::config::StorageMode::EphemeralSqlite => {
            let dir = crate::runtime::data_dir().ok_or_else(|| anyhow::anyhow!("no data dir"))?;
            std::fs::create_dir_all(&dir)?;
            crate::store::sqlite::SqliteStore::open_path(&dir.join("ctxpane.db"))
        }
    }
}

fn push_pad(name: &str) -> anyhow::Result<()> {
    if !is_valid_pad_name(name) {
        anyhow::bail!("invalid scratchpad name '{name}': use only [A-Za-z0-9-]");
    }
    let dir = scratchpad_dir()?;
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    }
    let mut content = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut content)?;
    let path = dir.join(format!("{name}.md"));
    let tmp = dir.join(format!(".{name}.md.tmp"));
    std::fs::write(&tmp, content.as_bytes())?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

fn pop_pad(name: &str) -> anyhow::Result<()> {
    if !is_valid_pad_name(name) {
        anyhow::bail!("invalid scratchpad name '{name}'");
    }
    let dir = scratchpad_dir()?;
    let path = dir.join(format!("{name}.md"));
    let content = std::fs::read_to_string(&path)?;
    print!("{}", content);
    Ok(())
}

fn pin_pad(name: &str) -> anyhow::Result<()> {
    if !is_valid_pad_name(name) {
        anyhow::bail!("invalid scratchpad name '{name}'");
    }
    let dir = scratchpad_dir()?;
    let marker = dir.join(format!("{name}.md.pin"));
    std::fs::write(&marker, b"")?;
    println!("pinned {name}");
    Ok(())
}

fn is_valid_pad_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn scratchpad_dir() -> anyhow::Result<std::path::PathBuf> {
    if let Ok(dir) = std::env::var("CTXPANE_SCRATCHPAD_DIR") {
        return Ok(std::path::PathBuf::from(dir));
    }
    let cfg = crate::config::Config::load(crate::runtime::default_config_path())?;
    Ok(crate::runtime::expand_tilde(&cfg.scratchpad.directory))
}
