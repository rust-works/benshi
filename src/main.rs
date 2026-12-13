//! The `benshi` command-line tool.

use std::io::IsTerminal;
use std::process::ExitCode;

use benshi::cli::Cli;
use clap::Parser;

#[tokio::main]
async fn main() -> ExitCode {
    // Diagnostics go to stderr, quiet unless `RUST_LOG` asks for more, so
    // stdout carries only the transcript.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .init();

    match Cli::parse().execute().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
