---
id: companion-voice-studio-ui-and-sdk
title: Voice & Senses UI picker, privacy badges, and SDK helpers for custom voice APIs
status: open
priority: 3
area: companion
files: [crates/lumap-app/src/editor/panels/steps/companion_studio.rs, crates/lumap-app/src/editor/panels/steps/companion_ui.rs, crates/lumap-core/src/companion/sdk.rs]
depends: [companion-byo-voice-api-and-local-tts, companion-agent-audio-push-and-lipsync]
added: 2026-12-30
---
Wire the custom voice model and voice API backends into the Companion Studio UI and the
generated developer kit so both non-technical users and developers can configure, preview,
and call custom voices cleanly.

What to build:
- In `companion_studio.rs` and `companion_ui.rs` (Voice & Senses):
  - Provider picker: Built-in OS voice, Local command (`LUMAP_TTS_CMD`), OpenAI-compatible
    server (Whisper/Kokoro/Piper/OpenAI), ElevenLabs, Cartesia.
  - Clear controls for base URL, model, voice ID, speed, and key status (stored via OS secret
    store; never printed back in plain text).
  - Plain-language privacy badge beside the provider: "Stays on this computer" (OS, local
    command, loopback URL) vs. "Audio/text sent to <host>" (remote HTTPS URL).
  - *Test voice* button that speaks one short sample at room volume (disabled during a live
    show or when muted, with a clear reason).
  - Accessible labels on every input/combo/button so `egui_kittest` UI tests can drive them.
- In `crates/lumap-core/src/companion/sdk.rs`:
  - Add `/api/companion/speak-audio` to the generated OpenAPI spec.
  - Add `speak_audio(audio_bytes, caption, mood=None, interrupt=False)` helpers to both the
    generated Python and Node companion clients, with concise docstrings and error handling.

Done when:
- `egui_kittest` UI tests switch providers, verify the privacy badge flips accurately between
  local and remote hosts, check that keys are never displayed in clear text, and click
  *Test voice* (refusing during show mode / muted state).
- SDK generator tests verify the OpenAPI spec, Python client, and Node client all expose
  `speak_audio` cleanly.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- document the Voice & Senses custom voice setup and privacy badges.
  - `docs/developers/companion-clients.md` -- update generated client examples with `speak_audio`.
- Docs sync & validation:
  - Rebuild `site/` with `cargo xtask docs` and run `cargo xtask check-docs`.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add entry when shipped.
