---
id: companion-agent-audio-push-and-lipsync
title: Let external agents push synthesized voice audio with spatial panning and lip-sync
status: open
priority: 2
area: companion
files: [crates/lumap-control/src/web/companion.rs, crates/lumap-control/src/web/mcp_route.rs, crates/lumap-sources/src/voice.rs, crates/lumap-core/src/companion/mod.rs]
depends: []
added: 2026-12-30
---
When a developer brings their own AI agent (Python, Node, OpenClaw, MCP client), they often
already generate audio with their own voice model or API (ElevenLabs, Cartesia, OpenAI,
Kokoro, F5-TTS, XTTS, CosyVoice). Today lumap only accepts text (`speak: true`) for OS TTS.
Add a first-class audio-push endpoint so any agent can send finished speech audio straight to
lumap's spatial speaker and mouth-animation pipeline.

What to build:
- Add `POST /api/companion/speak-audio` (and matching MCP tool `companion_speak_audio` in the
  `companion` profile) protected by the same Bearer token, role/rights checks, and rate limits
  as `POST /api/companion/say`.
- Request formats:
  - `audio/wav` (PCM s16/f32, validated header) or bounded JSON `{ caption, mood?, format, audio_base64, interrupt? }`.
  - Optional `caption` shown in the speech bubble simultaneously with playback (required for
    accessibility when muted or for deaf viewers).
- Playback and room integration:
  - Decode and validate strictly in memory (or a short-lived temp file under the app sandbox,
    never trusting client filenames or paths).
  - Route audio through the same spatial voice panner as `spatial_voice` so the voice follows
    the companion across the wall.
  - Compute a lightweight RMS envelope (e.g. 20-30 Hz frames) during playback to drive the
    companion's speaking mouth/pulse animation accurately (`lip_sync_level`).
  - Respect Mute Room, Focus mode, blackout, quiet hours, show-mode silence, and `interrupt`
    (cancelling the previous utterance immediately on barge-in).
- Abuse and safety caps:
  - Hard maximum payload size (e.g. 4 MiB), maximum duration (e.g. 30 s), sample-rate bounds,
    and per-minute token-bucket rate limit.
  - Reject malformed headers, unsupported codecs, or oversized bodies with `400`/`413`/`429`
    without panicking or blocking the HTTP thread.
  - Never fetch remote audio URLs passed by an agent unless explicitly opted in through the
    SSRF-guarded fetcher (prefer direct pushed bytes).

Done when:
- Integration tests drive `POST /api/companion/speak-audio` with valid WAV bytes, invalid
  headers, oversized payloads, unauthorized tokens, muted-room state, and `interrupt: true`,
  verifying spatial routing, RMS lip-sync envelope values, caption display, and clean error
  codes.
- MCP `companion_speak_audio` schema and tool dispatch are covered by tests in `mcp_route.rs`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/companion.md` -- document `POST /api/companion/speak-audio`, limits, and lip-sync behavior.
  - `docs/developers/companion-clients.md` -- add Python and Node examples pushing synthesized audio.
  - `docs/developers/mcp.md` -- add `companion_speak_audio` to the `companion` profile table.
- Docs sync & validation:
  - Rebuild `site/` with `cargo xtask docs` and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans):
  - Record payload limits, codec validation, and RMS lip-sync framing in `docs/adr/NNNN-companion-byo-voice-backends.md`.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- document agent audio push when shipped.
