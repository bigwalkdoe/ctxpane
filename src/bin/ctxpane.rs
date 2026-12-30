use clap::Parser;
use ctxpane::cli::{Cli, run};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();
    #[cfg(feature = "arcvanti-license-sdk")]
    ctxpane::license::check().await?;
    let cli = Cli::parse();
    run(cli).await
}
