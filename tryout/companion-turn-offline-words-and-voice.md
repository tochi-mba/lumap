---
id: companion-turn-offline-words-and-voice
title: AI Companion instant turn reaction, offline room words, One-Box, voice, and hush
status: untested
priority: 1
area: companion
gear: [laptop-only]
session: laptop-5min
todos: [companion-answers-at-once, companion-knows-the-rooms-words, companion-one-safe-voice, companion-one-box, companion-round-face-readable-words, companion-shh]
added: 2026-12-18
last_tested: ""
---

## Setup

- Open lumap on the laptop with audio unmuted and **Simulated wall** visible.
- Open the **Companion** workspace / panel and place a Companion face on a wall surface.

## Steps to try

1. Send a plain offline room command in **One-Box** (for example: `"hide the ambient room pieces"`, `"quiet for an hour"`, or `"undo all that"`).
2. Watch the Companion wall face and turn status pill during a turn: confirm immediate wall reaction, three-dot thinking animation, and progressive feedback if a remote LLM is slow or offline.
3. Enable **Speak aloud (TTS)** while background music or an ambient piece plays; verify speech reads sentence-by-sentence, ducks background audio cleanly, and stops cleanly on interrupt.
4. Check the Companion bubble on a wall surface and verify the square face projection and adaptive bubble font size fit without dropping words.
5. Test Companion manners: switch talk policy between *Only when I talk to it*, *Now and then*, and *Never speaks*, and test the open-palm hush / **Shh** action.

## What good looks like

- Offline room commands resolve immediately via `AmbientListing::resolve` with 2-minute pronoun context and multi-step undo.
- Speech bubbles stay legible inside their plate with no clipped words, and TTS ducks music smoothly without spawning runaway OS processes.
- **Copy Companion API URL** works in one click and progressive turn states (listening, thinking, timeout) remain clear.

## Edge cases to poke

- Send two Companion messages back-to-back mid-speech to confirm the previous voice output cancels cleanly without overlapping audio.
- Point `Companion` at an unreachable LLM endpoint and verify the 2.5 s / 6 s / 20 s progressive timeout feedback never locks the UI.
- Toggle **Never speaks** and trigger a hush gesture, then verify ambient reminders stay silent.
