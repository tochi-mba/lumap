---
id: companion-byo-stt-and-realtime-voice
title: Pluggable STT API and realtime voice session support for the companion
status: open
priority: 2
area: companion
files: [crates/lumap-core/src/companion/privacy.rs, crates/lumap-core/src/companion/mod.rs, crates/lumap-control/src/web/companion.rs]
depends: []
added: 2026-12-30
---
Today companion voice input relies on `lumap-ears` or a custom local `LUMAP_STT_CMD` process.
Add pluggable speech-to-text (STT) API and bidirectional realtime voice provider hooks so
users can plug in Whisper servers, Deepgram, OpenAI Realtime, or Gemini Live while preserving
lumap's explicit local-vs-cloud privacy guarantees.

What to build:
- Extend `[companion.mic]` config with optional STT provider settings:
  1. `local` (default: `lumap-ears` or `LUMAP_STT_CMD`).
  2. `openai_compat`: posts VAD-segmented utterance WAV clips to `/v1/audio/transcriptions`
     (covers OpenAI Whisper, faster-whisper-server, whisper.cpp HTTP, LocalAI).
  3. `deepgram`: sends utterances to Deepgram's transcription endpoint with configurable model
     and language.
  4. `realtime_bridge`: optional local loopback or TLS WebSocket adapter specification so an
     external agent can stream low-latency bidirectional audio (e.g. OpenAI Realtime API or
     Gemini Live API) into lumap's `user_speech` events and out through the companion audio
     sink with barge-in cancellation.
- Privacy and consent gates (non-negotiable):
  - Default strictly to `local`; cloud STT requires an explicit user toggle showing the exact
    destination host before any microphone audio leaves the PC.
  - Wake word detection and VAD stay local so raw room audio is not streamed continuously when
    idle or muted.
  - Honor `mic.muted`, `push_to_talk`, show mode, and hardware disconnect cleanly; stop
    capture and drop buffered audio immediately when muted.
  - Keep API keys in the OS secret store or env vars only; never persist keys in `.lumap.toml`
    or emit them in logs/errors.
  - Emit structured `user_speech` events with transcript source (`local` vs. `remote:<host>`)
    and confidence, without persisting raw recordings to disk.

Done when:
- Unit and integration tests cover local-only default, explicit cloud-consent refusal when off,
  muted/push-to-talk gating, VAD-bounded upload size, API-key redaction, and barge-in stopping
  active playback against local fake STT/bridge endpoints.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- explain local vs. cloud mic modes and privacy consent.
  - `docs/developers/companion.md` -- document `[companion.mic]` provider fields and realtime bridge contract.
- Docs sync & validation:
  - Update `docs/terms.json` if needed, rebuild `site/` with `cargo xtask docs`, and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans):
  - `docs/adr/NNNN-companion-voice-input-privacy.md` -- document local VAD gating, cloud opt-in flow, and barge-in state machine.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add entry when shipped.
  - Add a `tryout/` card for real-room mic/barge-in testing over music.
