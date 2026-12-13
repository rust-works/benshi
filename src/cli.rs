//! The command-line interface.
//!
//! Provider-namespaced: each source (YouTube today; Vimeo, podcast feeds, …
//! later) lives under its own subcommand so per-source argument shapes and
//! help text stay clean.

pub mod fetch;
pub mod format;
pub mod youtube;

use anyhow::Result;
use clap::{Parser, Subcommand};

/// Fetch transcripts and captions from media platforms.
#[derive(Parser)]
#[command(name = "benshi", version)]
pub struct Cli {
    /// The subcommand to execute.
    #[command(subcommand)]
    pub command: Command,
}

/// A provider-less auto-detecting `fetch`, plus one namespace per media
/// platform.
#[derive(Subcommand)]
pub enum Command {
    /// Fetch a transcript, auto-detecting the source from the locator.
    Fetch(fetch::FetchCommand),
    /// YouTube: fetch captions, list available languages, and inspect video metadata.
    Youtube(youtube::YoutubeCommand),
}

impl Cli {
    /// Dispatches to the selected provider.
    pub async fn execute(self) -> Result<()> {
        match self.command {
            Command::Fetch(cmd) => cmd.execute().await,
            Command::Youtube(cmd) => cmd.execute().await,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::cli::format::CliFormat;

    #[test]
    fn command_fetch_variant() {
        let cmd = Cli {
            command: Command::Fetch(fetch::FetchCommand {
                url: "https://youtu.be/dQw4w9WgXcQ".to_string(),
                lang: "en".to_string(),
                format: CliFormat::Srt,
                auto: false,
                translate: None,
                output: None,
            }),
        };
        assert!(matches!(cmd.command, Command::Fetch(_)));
    }

    /// Drives the `Fetch` dispatch arm end-to-end: an unrecognised locator
    /// fails fast with the typed `InvalidLocator` error before any network
    /// call — exercising `Cli::execute` → `FetchCommand::execute`
    /// → `detect`.
    #[tokio::test]
    async fn fetch_dispatch_surfaces_unrecognised_locator() {
        let cmd = Cli {
            command: Command::Fetch(fetch::FetchCommand {
                url: "https://vimeo.com/76979871".to_string(),
                lang: "en".to_string(),
                format: CliFormat::Srt,
                auto: false,
                translate: None,
                output: None,
            }),
        };
        let err = cmd.execute().await.unwrap_err();
        assert!(err.to_string().contains("invalid transcript locator"));
    }

    #[test]
    fn command_youtube_variant() {
        let cmd = Cli {
            command: Command::Youtube(youtube::YoutubeCommand {
                command: youtube::YoutubeSubcommands::Info(youtube::info::InfoCommand {
                    url: "https://youtu.be/dQw4w9WgXcQ".to_string(),
                    output: youtube::info::InfoOutput::Table,
                }),
            }),
        };
        assert!(matches!(cmd.command, Command::Youtube(_)));
    }
}
