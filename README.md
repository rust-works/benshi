<p align="center">
  <img src="assets/benshi.svg" width="256" alt="benshi: a silent-film narrator standing beside the screen">
</p>

# benshi

[![CI](https://github.com/rust-works/benshi/actions/workflows/ci.yml/badge.svg)](https://github.com/rust-works/benshi/actions/workflows/ci.yml)

Fetch transcripts and captions from YouTube, from the command line or over MCP.

The *benshi* (弁士) narrated Japanese silent films live, standing beside the
screen. This one tells you what was said.

## Install

```bash
cargo install --git https://github.com/rust-works/benshi                  # benshi
cargo install --git https://github.com/rust-works/benshi --features mcp   # benshi and benshi-mcp
```

benshi needs Rust 1.89 or newer. It is not on crates.io yet.

## Use

Quote URLs: an unquoted `?` is a glob in most shells.

```bash
# Detect the source from the URL and print SubRip captions
benshi fetch 'https://www.youtube.com/watch?v=jNQXAC9IVRw'

# Plain text, or WebVTT written to a file
benshi youtube fetch jNQXAC9IVRw -o txt
benshi youtube fetch jNQXAC9IVRw -o vtt --out-file me-at-the-zoo.vtt

# What captions and metadata a video has
benshi youtube list-langs jNQXAC9IVRw
benshi youtube info jNQXAC9IVRw -o json

# Keep a channel's transcripts in a directory
benshi youtube sync @RickAstleyYT --out ./transcripts --auto
```

Auto-generated (speech recognition) captions are used only with `--auto`.
`sync`, its output layout, errors and locator forms are described in
[docs/youtube.md](docs/youtube.md).

## MCP server

`benshi-mcp` speaks the Model Context Protocol over stdio and offers three
read-only tools: `youtube_fetch`, `youtube_info` and `youtube_list_langs`.

```bash
claude mcp add benshi -- benshi-mcp
```

## Debugging

`RUST_LOG=benshi=debug` logs each YouTube request to stderr, without query
strings.

## Coming from `omni-dev transcript`

benshi is the transcript feature of
[omni-dev](https://github.com/rust-works/omni-dev), moved to its own project.

| omni-dev | benshi |
|---|---|
| `omni-dev transcript fetch` | `benshi fetch` |
| `omni-dev transcript youtube …` | `benshi youtube …` |
| `transcript_youtube_*` MCP tools | `youtube_*` tools on `benshi-mcp` |

`sync` writes the same files, so an existing output directory carries over. The
deprecated `youtube fetch --format` flag is gone: use `-o`.

## Development

```bash
cargo test --features mcp
cargo clippy --all-targets --features mcp -- -D warnings

# Tests that call youtube.com, not run in CI
RUSTFLAGS='--cfg online_tests' cargo test online_
```

## License

BSD-3-Clause. See [LICENSE](LICENSE). The lettering in the logo is drawn from
[Shippori Mincho](https://github.com/google/fonts/tree/main/ofl/shipporimincho)
(SIL Open Font License).
