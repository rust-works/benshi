//! Transcript and caption fetching from media platforms.
//!
//! A source-agnostic library for retrieving transcripts and captions, with
//! YouTube as the first source. The [`source::TranscriptSource`] trait is the
//! extension point: concrete sources live under [`sources`], format converters
//! under [`mod@format`], and shared value types ([`cue::Cue`],
//! [`source::Transcript`]) are reused across all sources.
//!
//! The library modules have no `clap` dependency; [`cli`] is a thin layer over
//! them.

pub mod cli;
pub mod cue;
pub mod detect;
pub mod error;
pub mod format;
#[cfg(feature = "mcp")]
pub mod mcp;
pub mod source;
pub mod sources;
pub mod time;

pub use cue::Cue;
pub use detect::detect;
pub use error::{Result, TranscriptError};
pub use format::Format;
pub use source::{FetchOpts, LanguageInfo, MediaInfo, TrackKind, Transcript, TranscriptSource};
