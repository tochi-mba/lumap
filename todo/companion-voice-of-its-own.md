---
id: companion-voice-of-its-own
title: A natural voice for the companion, made on this computer
status: open
priority: 3
area: companion
files: []
depends: []
added: 2026-12-15
---

Check the licences of the program and of every voice before anything ships.

The plan: A voice of its own.

**What.** A natural voice, offline, chosen by ear.
**Why the user would notice.** The built-in voice sounds like a machine; this sounds like a
character.
**How.** A second `Speaker` in `companion-one-safe-voice`: the Pocket TTS Rust program as a
helper, two processor cores, started when the companion is switched on, streaming, so the first
words play while the rest is made. An optional download with size and credit shown. Offer six
voices, only those under CC0 or CC-BY, each with *Listen*. A little pitch and pace from energy
(10) and a soft echo in deep night. No cloning of anyone. Keep the Windows voice as the plain
choice and the fallback.
**Files.** `sources/voice.rs`, `installer/`, the studio, the credits page.
**Needs.** `companion-one-safe-voice`. Measure first: start time and load on the owner's laptop
while a show plays; give it up if it drops frames. Check that the program holds no GPL part.
**Risk and fallback.** Too heavy: the Windows voice, by itself, with one line saying so. The
download page asks for an account, so lumap must be allowed to host the files; CC-BY allows it
with credit.
**Done when.** Tests: the fake helper streams, stops and fails over; every voice in the list has
its licence beside it. Visible: press *Listen*. **Size** medium. **Value** 3. **Sure** 3.

**Order to build.** 1, 9 and 6 make today's companion safe and usable. 2 and 4 make it feel right.
3 makes it work for everyone. Then 5, 8, 10, 11. Ears (7) after 3, because good ears with nothing
to understand are worthless.

**Think bigger.** With 3, 7, 10 and 11 together the wall has a resident that stands on the real
shelf, hears its name over the music, turns its head, points at the two places it could mean, and
does what was asked before the sentence has faded, with the internet cable out. No speaker, robot
or phone assistant found here knows the furniture. From there: it hosts the evening (explains the
game, keeps score, names the winner's phone), reads the doorbell notice and points at the door,
and shows a guest where the light switch is by lighting the wall around it.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-companion-voice-of-its-own.md -- document sidecar/process IPC protocol, hardware/helper fallback behavior, and model licensing boundaries.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
