---
id: companion-real-ears
title: Hold a button and talk to the companion, with nothing leaving the computer
status: open
priority: 2
area: companion
files: [crates/lumap-app/src/editor/panels/steps/companion_studio.rs, installer/fetch-models.ps1, crates/lumap-session/src/state/companion_mic.rs, crates/lumap-core/src/companion/privacy.rs]
depends: []
added: 2026-12-15
---

First step, and a stop if it fails: measure the recogniser's speed on a four-core laptop while a
show plays. Check the licence of every part before it ships.

What is wrong: **The microphone helper runs even in Private.** Seen in code; only with the
variable set. `hub.bridge.poll_transcripts()` starts it at :198, before the checks for off, muted
and Private at :203-208. It is never told about push to talk (`set_push_to_talk` only stores a
flag, :128), never restarted, and a command with arguments cannot start (:77, the whole line is
taken as the program's name). *Fix:* decide before starting; stop the child when the answer
becomes no.

What is wrong: **Push to talk loses the words.** Seen in code. A sentence counts only if the
button is still on when its text arrives (`filter_utterance` :174-175), and the text always
arrives after the talking ends. The help says "hold", the button is click-on, click-off
(`companion_studio.rs:164`). *Fix:* stamp the sound, not the text.

What is wrong: **The wake word is brittle.** Seen in code. It must be the first word ("Hey Nova"
fails), and the name alone does nothing at all (:183-185). It is a second setting beside the
companion's name, so renaming it leaves the old word. *Fix:* the name is the wake word; accept it
in the first three words; the name alone makes it look up and listen.

The plan: Real ears, on this computer only.

**What.** Hold a button and talk. No account, no internet, nothing kept.
**Why the user would notice.** It is what "a companion you can talk to" means.
**How.** A separate helper program `lumap-ears`, so a crash or a heavy library never touches the
show, and so the main program keeps its no-unsafe rule. It uses sherpa-onnx with Silero VAD and
Moonshine's small streaming English model (the tiny one on a slow machine, chosen by a one-second
test). It speaks lines of JSON on its standard streams: `open`, `close`, `partial`, `final`,
`level`, `error`. lumap starts it **only** when ears are on, not muted, and the tier allows it,
and stops it otherwise. The models are an optional download the owner asks for once, with the size
shown and the file checked by its SHA-256, like `fetch-models.ps1`.
- *Hold to talk* first and by default: the button on the card, a key, or a button on any game
  controller through the existing pad map. Sound from 0.3 s before the press to 0.5 s after the
  release counts, by the sound's own time.
- *Listen for its name* second and off by default: only while someone speaks is anything
  transcribed; the name must be in the first three words; the rest is thrown away at once. The
  name alone gives a look and a 6 s window to speak.
- *After it asks a question*, listen 6 s for the answer, shown on the wall.
- Deaf while it talks and for 0.3 s after, so it never answers itself.
- The listening sign is the face itself, plus a small signal dot on the wall that only the open
  microphone can light.

**Files.** new `crates/lumap-ears`, `session/state/companion_mic.rs` (a bridge that is told
everything), `core/companion/privacy.rs`, `installer/`,
`app/editor/panels/steps/companion_studio.rs`.
**Needs.** `companion-answers-at-once`, `companion-knows-the-rooms-words` and `companion-one-box`.
The speed on the owner's 2019 four-core laptop must be measured first; the published figures are
from faster machines.
**Risk and fallback.** Music and friends defeat it: hold to talk needs no name, and closed words
from the room's listing correct near misses. Too slow: the tiny model, then typing.
**Done when.** Tests with a fake ear: Private starts no process; words spoken while held count
although the text comes later; nothing is written to disk. A recorded set of 60 sentences with
music reaches 85 % right action. Visible: hold, "dim the room", it dims within a second. **Size**
large. **Value** 5. **Sure** 3.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-companion-real-ears.md -- document permission/privacy tier boundaries, external helper / secret handling, and local-only/SSRF invariants.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
