//! MCP server exposing YouTube transcripts as read-only tools.
//!
//! Each tool constructs a [`Youtube`] source and calls the same
//! [`TranscriptSource`] trait methods the CLI uses. `sync` writes to the
//! filesystem, so it has no MCP form.

use anyhow::{Context, Result};
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{
        CallToolResult, ContentBlock as Content, Implementation, ServerCapabilities, ServerConfig,
    },
    schemars, tool, tool_handler, tool_router, ErrorData as McpError, ServerHandler,
};
use serde::Deserialize;

use crate::format::Format;
use crate::source::{FetchOpts, TranscriptSource};
use crate::sources::youtube::Youtube;

/// The largest tool response returned before truncation, in bytes.
const MAX_RESPONSE_BYTES: usize = 100 * 1024;

/// Rendering for a fetched transcript.
#[derive(Debug, Clone, Copy, Default, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TranscriptFormat {
    /// Plain text — cue text only, one cue per line (default; most readable).
    #[default]
    Txt,
    /// SubRip (`.srt`), with timing.
    Srt,
    /// WebVTT (`.vtt`), with timing.
    Vtt,
    /// JSON — the full transcript struct (cues + metadata).
    Json,
}

impl From<TranscriptFormat> for Format {
    fn from(value: TranscriptFormat) -> Self {
        match value {
            TranscriptFormat::Txt => Self::Txt,
            TranscriptFormat::Srt => Self::Srt,
            TranscriptFormat::Vtt => Self::Vtt,
            TranscriptFormat::Json => Self::Json,
        }
    }
}

/// Parameters for the `youtube_fetch` tool.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TranscriptFetchParams {
    /// YouTube video URL or bare 11-character video ID.
    pub url: String,
    /// Preferred caption language (e.g. `en`, `en-US`). Prefix fallback applies
    /// (`en` matches `en-US`). Defaults to `en`.
    #[serde(default = "default_lang")]
    pub lang: String,
    /// Output rendering. Defaults to `txt`.
    #[serde(default)]
    pub format: TranscriptFormat,
    /// Allow falling through to auto-generated (ASR) captions when no manual
    /// track matches. Defaults to `false`.
    #[serde(default)]
    pub auto: bool,
    /// Synthesise a translated track in this target language when no native
    /// track matches.
    #[serde(default)]
    pub translate: Option<String>,
}

fn default_lang() -> String {
    "en".to_string()
}

/// Parameters for the `youtube_info` and
/// `youtube_list_langs` tools.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TranscriptLocatorParams {
    /// YouTube video URL or bare 11-character video ID.
    pub url: String,
}

/// The benshi MCP server.
#[derive(Clone)]
pub struct BenshiServer {
    tool_router: ToolRouter<Self>,
}

impl BenshiServer {
    /// Creates a server with every transcript tool registered.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tool_router: Self::youtube_tool_router(),
        }
    }
}

impl Default for BenshiServer {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for BenshiServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("benshi-mcp", env!("CARGO_PKG_VERSION")))
    }
}

#[tool_router(router = youtube_tool_router)]
impl BenshiServer {
    /// Tool: fetch a YouTube transcript and render it.
    #[tool(
        description = "Fetch the transcript for a YouTube video and return it rendered as text. \
                       Read-only. Mirrors `benshi youtube fetch`. `format` is `txt` \
                       (default, one cue per line), `srt`, `vtt`, or `json`. `lang` defaults to \
                       `en` (prefix fallback: `en` matches `en-US`). Set `auto = true` to allow \
                       auto-generated (ASR) captions when no manual track matches; set `translate` \
                       to request a machine-translated track in that language."
    )]
    pub async fn youtube_fetch(
        &self,
        Parameters(params): Parameters<TranscriptFetchParams>,
    ) -> Result<CallToolResult, McpError> {
        let rendered = run_fetch(params).await.map_err(|e| tool_error(&e))?;
        Ok(CallToolResult::success(vec![Content::text(truncate(
            rendered,
            MAX_RESPONSE_BYTES,
        ))]))
    }

    /// Tool: fetch top-level metadata about a YouTube video.
    #[tool(
        description = "Fetch top-level metadata about a YouTube video (title, author, duration, \
                       available caption tracks) as YAML. Read-only. Mirrors \
                       `benshi youtube info`."
    )]
    pub async fn youtube_info(
        &self,
        Parameters(params): Parameters<TranscriptLocatorParams>,
    ) -> Result<CallToolResult, McpError> {
        let yaml = run_info(&params.url).await.map_err(|e| tool_error(&e))?;
        Ok(CallToolResult::success(vec![Content::text(yaml)]))
    }

    /// Tool: list the caption tracks available on a YouTube video.
    #[tool(
        description = "List the caption tracks available on a YouTube video (code, name, and \
                       whether each is manual, auto-generated, or translated) as YAML. Read-only. \
                       Mirrors `benshi youtube list-langs`."
    )]
    pub async fn youtube_list_langs(
        &self,
        Parameters(params): Parameters<TranscriptLocatorParams>,
    ) -> Result<CallToolResult, McpError> {
        let yaml = run_list_langs(&params.url)
            .await
            .map_err(|e| tool_error(&e))?;
        Ok(CallToolResult::success(vec![Content::text(yaml)]))
    }
}

/// Surfaces an error chain to the MCP client.
fn tool_error(error: &anyhow::Error) -> McpError {
    McpError::internal_error(format!("{error:#}"), None)
}

/// Cuts `text` to at most `limit` bytes on a character boundary and says so.
fn truncate(mut text: String, limit: usize) -> String {
    if text.len() <= limit {
        return text;
    }
    let total = text.len();
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text.push_str(&format!("\n[truncated: {end} of {total} bytes shown]"));
    text
}

/// Fetches a transcript and renders it in the requested format. Shares the
/// `Youtube` source and `Format::render` with the CLI's `fetch` command.
async fn run_fetch(params: TranscriptFetchParams) -> Result<String> {
    let yt = Youtube::new()?;
    let opts = FetchOpts {
        language: params.lang,
        allow_auto: params.auto,
        translate_to: params.translate,
    };
    let transcript = yt.fetch(&params.url, &opts).await?;
    Format::from(params.format)
        .render(&transcript)
        .context("Failed to render transcript")
}

/// Fetches media metadata and serializes it as YAML. `?` converts the
/// transcript-specific error into `anyhow` at the boundary.
async fn run_info(url: &str) -> Result<String> {
    let yt = Youtube::new()?;
    let info = yt.info(url).await?;
    // patchcov: coverage ignore reason="network-bound: reached only after Youtube::info fetches a real video page, which a unit test must not do; the serializer call is a plain to_string"
    serde_norway::to_string(&info).context("Failed to serialize media info as YAML")
    // patchcov: coverage end
}

/// Lists available caption tracks and serializes them as YAML.
async fn run_list_langs(url: &str) -> Result<String> {
    let yt = Youtube::new()?;
    let langs = yt.list_languages(url).await?;
    // patchcov: coverage ignore reason="network-bound: reached only after Youtube::list_languages fetches a real video page, which a unit test must not do; the serializer call is a plain to_string"
    serde_norway::to_string(&langs).context("Failed to serialize languages as YAML")
    // patchcov: coverage end
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn fetch_params_require_url_and_default_lang() {
        assert!(serde_json::from_str::<TranscriptFetchParams>("{}").is_err());
        let p: TranscriptFetchParams = serde_json::from_str(r#"{"url": "abc"}"#).unwrap();
        assert_eq!(p.url, "abc");
        assert_eq!(p.lang, "en");
        assert!(matches!(p.format, TranscriptFormat::Txt));
        assert!(!p.auto);
    }

    #[test]
    fn locator_params_require_url() {
        assert!(serde_json::from_str::<TranscriptLocatorParams>("{}").is_err());
        let p: TranscriptLocatorParams = serde_json::from_str(r#"{"url": "abc"}"#).unwrap();
        assert_eq!(p.url, "abc");
    }

    #[test]
    fn format_maps_to_library_format() {
        assert_eq!(Format::from(TranscriptFormat::Txt), Format::Txt);
        assert_eq!(Format::from(TranscriptFormat::Srt), Format::Srt);
        assert_eq!(Format::from(TranscriptFormat::Vtt), Format::Vtt);
        assert_eq!(Format::from(TranscriptFormat::Json), Format::Json);
    }

    #[test]
    fn truncate_keeps_short_text_and_cuts_on_a_char_boundary() {
        assert_eq!(truncate("abc".to_string(), 3), "abc");
        let cut = truncate("aéé".to_string(), 2);
        assert!(cut.starts_with("a\n[truncated: 1 of 5 bytes"), "{cut}");
    }

    #[test]
    fn server_registers_the_three_tools() {
        let mut names: Vec<String> = BenshiServer::new()
            .tool_router
            .list_all()
            .into_iter()
            .map(|t| t.name.to_string())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["youtube_fetch", "youtube_info", "youtube_list_langs"]
        );
    }

    #[test]
    fn server_info_names_benshi() {
        let info = BenshiServer::new().get_info();
        assert_eq!(info.server_info.name, "benshi-mcp");
        assert_eq!(info.server_info.version, env!("CARGO_PKG_VERSION"));
        assert!(info.capabilities.tools.is_some());
    }
}
