# YouTube

## `fetch` flags

`benshi youtube fetch <url>`:

| Flag | Default | Effect |
|---|---|---|
| `--lang <code>` | `en` | Preferred language. Prefix fallback applies: `en` matches `en-US`. |
| `-o`, `--output <fmt>` | `srt` | One of `srt`, `vtt`, `txt`, `json`. |
| `--auto` | off | Allow falling through to auto-generated captions. |
| `--translate <lang>` | none | Synthesise a translated track when no native track matches. |
| `--out-file <path>` | stdout | Write to a file instead of stdout. |

`benshi fetch <url>` detects the source from the URL. It takes the same flags,
except that the format is `--format` and `-o` names the output file.

## Incremental and full sync

`sync` reads the channel's RSS feed (about the 15 newest uploads), newest first,
and stops at the first video already on disk. `--full` walks the whole upload
history and fills any gaps.

### `sync` output layout and metadata sidecars

`sync` enumerates a channel's videos and writes, per video, into
`<out>/<channel-id>/`:

- a **transcript** `<video-id>.<lang>.<format>` (e.g. `dQw4w9WgXcQ.en.srt`); and
- a **metadata sidecar** `<video-id>.meta.yaml` — one per video,
  language-independent, written atomically (temp file + rename).

"Already synced" is filesystem state: an existing transcript file means the
transcript is skipped. Sidecars are planned by a separate **directory scan** of
`<out>/<channel-id>/` (every transcript file is a synced video; `*.meta.yaml`
and in-flight `.*`/`*.tmp` files are ignored), so backfill and refresh cover the
full set of already-synced videos **without** re-enumerating the channel
(`--full`) and **without** touching the bot-gated transcript path. A video with
no usable transcript leaves no anchor file and so gets no sidecar.

Metadata is fetched with a single **WEB-client** `/player` call — un-gated, no
`visitorData` bootstrap — which carries the `microformat` block (publish date,
like count, category) that the transcript path does not read. Metadata
failures are tallied separately and never block or fail transcript syncing.

A sidecar looks like:

```yaml
schema: 1
video_id: dQw4w9WgXcQ
title: Rick Astley - Never Gonna Give You Up (Official Video) (4K Remaster)
channel: Rick Astley
channel_id: UCuAXFkgsw1L7xaCfnd5JJOw
channel_url: http://www.youtube.com/@RickAstleyYT
category: Music
published_at: 2009-10-24T23:57:33-07:00
duration_seconds: 213
description: |
  The official video for "Never Gonna Give You Up" by Rick Astley.
keywords:
  - rick astley
view_count: 1781429760
like_count: 19148727
is_live_content: false
is_unlisted: false
thumbnail_url: https://i.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg
fetched_at: 2026-06-11T03:12:45Z
```

`fetched_at` (UTC) is the snapshot time for the point-in-time `view_count` /
`like_count`, and the staleness key for refresh. `schema: 1` versions the
format. `microformat`-sourced fields (`like_count`, `category`, `published_at`,
`is_unlisted`, …) are omitted when absent — `like_count` when ratings are
disabled, all of them for private/removed videos (the sidecar is then written
from `videoDetails` alone).

#### `sync` metadata flags

| Flag                                  | Default | Effect                                                                                          |
|---------------------------------------|---------|------------------------------------------------------------------------------------------------|
| `--refresh-metadata-older-than <spec>`| —       | Re-fetch sidecars whose `fetched_at` predates `<spec>`. Missing sidecars are always backfilled. |

`<spec>` accepts an absolute date (`YYYY-MM-DD`, midnight UTC), a full RFC 3339
timestamp, or a relative spec `<N> <unit>[s] ago` (units: `minute`, `hour`,
`day`, `week`, `month`, `year`) resolved against now. Without the flag, no
refresh occurs; missing sidecars are still downloaded. An invalid spec errors at
plan time.

### Locator forms

`<url>` accepts any of:

- `https://www.youtube.com/watch?v=<id>` (extra query params ignored)
- `https://youtu.be/<id>` (with optional trailing query / fragment)
- `https://www.youtube.com/shorts/<id>`
- `https://www.youtube.com/embed/<id>`
- A bare 11-character video ID like `jNQXAC9IVRw`

### Errors

Failures surface as typed variants of
`TranscriptError`
rather than generic HTTP errors:

| Variant                       | When                                                                  |
|-------------------------------|-----------------------------------------------------------------------|
| `InvalidLocator`              | URL did not parse, or bare ID failed validation.                      |
| `LanguageNotFound`            | No track matched `--lang` (manual or, with `--auto`, ASR).            |
| `AutoCaptionsRequireOptIn`    | Only ASR matched, but `--auto` was not passed.                        |
| `PlayabilityRefused`          | Age-gated, region-locked, removed, or login-required (carries status).|
| `MissingVisitorData`          | YouTube watch-page format drifted; bootstrap regex needs retuning.    |
| `ParseError`                  | InnerTube or json3 response did not match the expected shape.         |
| `Http`                        | Non-2xx response from YouTube.                                        |

## Library layout

The library has no `clap` dependency; `src/cli/` is a thin layer over it.

```
src/
  cue.rs, source.rs, error.rs   # value types and the TranscriptSource trait
  detect.rs                     # URL to source
  format.rs, format/            # srt, vtt, txt, json
  sources/youtube.rs, youtube/  # the YouTube source and its parsers
```

To add a source, implement `TranscriptSource` in `src/sources/<name>.rs`, add a
probe to `detect`, and add a subcommand under `src/cli/`.

## YouTube refresh signals

The YouTube source pins an InnerTube client (currently `VISIONOS`) whose
values drift over months as YouTube tightens its bot-detection signals. It
follows the client [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) uses when it
runs no player JavaScript. When `/player` starts returning empty or refused
responses for known-healthy videos, refresh the values below. "Made for kids"
videos are the exception: the `VISIONOS` client cannot play them, so a refusal
for one is expected.

- The client constants and `USER_AGENT` in
  [`innertube.rs`](../src/sources/youtube/innertube.rs) — compare
  them with `yt-dlp`'s `_DEFAULT_JSLESS_CLIENTS` and `INNERTUBE_CLIENTS`. A
  client can stop working altogether, so a version bump may not be enough.
- The `visitorData` regex in
  [`watch_page.rs`](../src/sources/youtube/watch_page.rs) — if
  the watch-page `ytcfg.set` block changes shape, the bootstrap will
  surface `MissingVisitorData` rather than silently fall through.

The `BROWSER_USER_AGENT` used for the watch-page bootstrap is independent
of the InnerTube User-Agent — they target different YouTube surfaces and
must not be conflated.

The metadata sidecar path (`sync`) reads a different surface again: the
**WEB-client** `/player` response and its `microformat.playerMicroformatRenderer`
block, parsed in
[`metadata.rs`](../src/sources/youtube/metadata.rs). This shape can
drift independently of the client constants above. If sidecars start
coming back empty or [`metadata::parse`] begins failing for known-healthy
videos, re-check the field paths there (`publishDate`, `likeCount`, the
`microformat` nesting) against a live WEB response — count fields in particular
have flipped between JSON string and number forms before, which the parser
tolerates but is the first thing to verify.

[`metadata::parse`]: ../src/sources/youtube/metadata.rs
