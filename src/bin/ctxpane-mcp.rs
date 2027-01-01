use ctxpane::cli::{Cli, Command, run};
use tracing_subscriber::EnvFilter;

/// Dedicated MCP stdio server entrypoint.
///
/// Thin shim: same startup as the `ctxpane` binary (logging, optional license
/// check) and dispatches to the `mcp` subcommand, so it behaves identically to
/// `ctxpane mcp` while giving MCP hosts a standalone server command.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();
    #[cfg(feature = "arcvanti-license-sdk")]
    ctxpane::license::check().await?;
    let cli = Cli {
        command: Command::Mcp,
    };
    run(cli).await
}