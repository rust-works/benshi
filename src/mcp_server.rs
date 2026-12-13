//! The `benshi-mcp` server: the transcript tools over stdio.

use std::process::ExitCode;

use benshi::mcp::BenshiServer;
use rmcp::{transport::stdio, ServiceExt};

#[tokio::main]
async fn main() -> ExitCode {
    // stdout is the protocol channel, so every diagnostic goes to stderr.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();

    let result = async {
        BenshiServer::new().serve(stdio()).await?.waiting().await?;
        anyhow::Ok(())
    }
    .await;
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
