---
id: companion-voice-of-its-own
title: A natural voice for the companion, made on this computer
status: open
priority: 3
area: companion
files: [crates/lumap-sources/src/voice.rs, crates/lumap-app/src/editor/panels/steps/companion_studio.rs]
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

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `trait Speaker` is in
`crates/lumap-sources/src/voice.rs` (about line 91); the Windows voice is started from
`crates/lumap-sources/src/live_input/os.rs` (the TTS launcher); the studio is
`crates/lumap-app/src/editor/panels/steps/companion_studio.rs`; optional downloads follow
`installer/fetch-models.ps1`. `companion-one-safe-voice` is no longer on the list (done or
renamed): the `Speaker` trait is there to build on. The numbers in "Order to build" and
"Think bigger" (1, 9, 6, 3, 7...) point at a plan that is not in this file; they are
background, not part of this task.

Not ready to build: three things come first and each can stop it. Do them as a study and
write the result in an ADR:
1. the licence of the Pocket TTS program and of each of the six voices (CC0 or CC-BY only;
   no GPL part), with the links;
2. the start time and the load on the owner's laptop while a show plays (give it up if a
   frame drops);
3. the owner's yes to lumap hosting the voice files itself (the upstream page wants an
   account), with the credit CC-BY asks for. Hosting and publishing are his to allow.

Done looks like, added: the fake-helper tests go through the `Speaker` trait as the
companion uses it. A test that with the download absent the Windows voice speaks and one
line says so. A UI test in `ui_tests/companion_studio_tests.rs` finds each voice by name,
its licence line beside it, and presses *Listen*. Nothing is downloaded without a press.

UI/UX:
- Where: the **AI Companion** card's studio, a row *Voice*. A list of names a person can
  tell apart ("Warm", "Bright", ...; not file names), each with *Listen* and its credit in
  small words. The plain Windows voice is first in the list and always there.
- First time: "A more natural voice is a 90 MB download. It runs on this computer and
  needs no internet after that. *Download it* / *Keep the plain voice*". Progress in words;
  failure says why and keeps the plain voice.
- *Listen* speaks one short line at the room's volume, and never during a live show.
- Too heavy on this computer: it goes back to the plain voice by itself and says once:
  "The natural voice made the picture stutter, so lumap went back to the plain one."
- In deep night the voice is quieter with the soft echo; a switch *Speak at night* decides
  whether it speaks at all (check what the night settings already offer and use that).
- No cloning: there is no way to add a voice from a recording. Say so in the guide.
- Deaf users and muted rooms: everything it says is also on the wall or the card as text,
  as today.
- Docs: `docs/interactive/companion.md`, the credits in `NOTICE.md`; CHANGELOG.

Split when taken: 1. the study and the ADR; 2. the helper as a second `Speaker` with
fail-over, behind the fake; 3. the list of voices with *Listen* and the download.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-companion-voice-of-its-own.md -- document sidecar/process IPC protocol, hardware/helper fallback behavior, and model licensing boundaries.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-30, audit): This task covers the built-in offline voice only (local synthesis with no voice cloning). Opt-in developer and bring-your-own voice API/local TTS/audio-push backends are tracked separately in `companion-byo-voice-api-and-local-tts`, `companion-agent-audio-push-and-lipsync`, and `companion-voice-studio-ui-and-sdk`.
