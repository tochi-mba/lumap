---
id: companion-byo-voice-api-and-local-tts
title: Bring-your-own voice API and local TTS command for the companion
status: open
priority: 2
area: companion
files: [crates/lumap-sources/src/voice.rs, crates/lumap-core/src/companion/mod.rs, crates/lumap-control/src/web/companion.rs]
depends: []
added: 2026-12-30
---
Add a pluggable TTS backend configuration under `[companion.voice]` so users and developers
can drive the companion's voice with their own local voice model or external voice API instead
of only the built-in OS speech synthesis (while keeping the OS voice as the safe default and
fallback).

What to build:
- Extend `Speaker` in `crates/lumap-sources/src/voice.rs` with configurable providers:
  1. `os` (default, existing Windows/platform TTS).
  2. `openai_compat`: POSTs JSON `{ model, input, voice, response_format, speed }` to a
     user-configured base URL's `/v1/audio/speech` endpoint. Covers OpenAI, Kokoro-FastAPI,
     Piper-HTTP, XTTS servers, LocalAI, and self-hosted proxies.
  3. `elevenlabs`: POSTs to ElevenLabs streaming/standard TTS endpoint with `voice_id` and
     model id.
  4. `cartesia`: POSTs to Cartesia Sonic TTS endpoint with `voice` id and sample format.
  5. `command`: runs a local helper configured via `LUMAP_TTS_CMD` (mirroring `LUMAP_STT_CMD`),
     passing text on stdin (never on the shell command line) and reading WAV/PCM on stdout.
- Persist non-secret settings (`provider`, `base_url`, `model`, `voice_id`, `speed`,
  `timeout_ms`) in `[companion.voice]` inside `.lumap.toml`. Never store API keys in
  `.lumap.toml`, logs, debug output, or error strings; read them only from the OS secret store
  or an explicit environment variable.
- Security and safety rules:
  - Require `https://` for any non-loopback endpoint; allow `http://` only for explicit
    loopback (`127.0.0.1`, `::1`, `localhost`).
  - Block non-loopback private/link-local/metadata IP literals and redirect downgrades
    (SSRF guard reusing the repo's webhook/address validation helpers where available).
  - Bound response bytes, request timeout, and queued utterance count; cancel in-flight
    synthesis on hush, Mute Room, Focus mode, blackout, or show start.
  - Fall back cleanly to OS TTS (or silent caption only) when the provider is unreachable,
    times out, or returns invalid audio, logging the reason without echoing credentials.
  - Keep everything the companion speaks visible as wall/card text for deaf users and muted
    rooms.

Done when:
- Unit tests cover each provider request shape, HTTPS/loopback enforcement, SSRF rejection,
  redirect/timeout/oversized-body failures, secret redaction in errors/Debug, and clean
  fallback to the OS `Speaker` using local fake HTTP servers and a fake helper process.
- No audio leaves this computer while `provider` is `os` or `command` (or loopback URL).

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- document voice provider choices and privacy rules.
  - `docs/developers/companion.md` -- document `[companion.voice]` config and `LUMAP_TTS_CMD` stdio contract.
- Docs sync & validation:
  - Update `docs/terms.json` if new user-facing terms are added, rebuild `site/` with `cargo xtask docs`, and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans):
  - `docs/adr/NNNN-companion-byo-voice-backends.md` -- record provider trait boundaries, credential storage, SSRF/TLS policy, and fallback rules.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry when shipped.
  - Add a `tryout/` card if physical speaker/latency verification on a show rig is needed.
