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

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `set_push_to_talk` is in
`crates/lumap-session/src/state/companion_mic.rs` (about line 171); `filter_utterance`
(about 338) and `poll_transcripts` (about 654) are in
`crates/lumap-core/src/companion/privacy.rs`; the card has *Hold to talk* and "Push-to-talk
mode" in `crates/lumap-app/src/editor/panels/steps/companion_studio.rs` (lines 94 to 96),
with the Private tier's words about line 244; model downloads and their SHA-256 are in
`installer/fetch-models.ps1`. There is no `crates/lumap-ears`.
`companion-answers-at-once`, `companion-knows-the-rooms-words` and `companion-one-box` are
no longer on the list (done or renamed). The line numbers above (:198, :203, :128, :77,
:174) were read on 2026-12-15 and have moved.

The three "What is wrong" faults at the top are bugs in what ships today and do not need
the new ears. Fix them first, as their own small change.

Done looks like, added: each of the three faults gets a test that fails today: Private
starts no helper process (through the fake spawner); words spoken while the button was held
count although the text arrives after release; "Hey Nova" wakes it and so does the name
alone. A UI test in `ui_tests/companion_studio_tests.rs` holds the button by its name
(press, wait, release) and sees the sentence taken. For the new ears: the speed study's
numbers are written in an ADR before any code; the 60-sentence set is a file in the
repository, recorded with made voices, never a real person's.

UI/UX:
- Where: the **AI Companion** card. *Hold to talk* is a button you hold: it must really be
  held (today it is click-on, click-off while the help says hold). Space or a chosen key
  does the same while the card has focus; a controller button through the pad map; on the
  phone remote the big *Hold to talk* button already exists for the owner's link.
- While it listens: the face on the wall changes and a small dot shows; on the card the
  words "Listening..." and a moving level, so it is not colour or the dot alone. When it
  stops: "Heard: dim the room" for 3 s.
- Words for the choices: *Hold a button to talk* (default), *Listen for its name* (off by
  default, with "The microphone is on while this is on. Nothing is kept or sent."), *Do not
  listen*.
- The download is asked for once, with its size and what it is: "To hear you without the
  internet, lumap needs a 60 MB listening model. *Download it* / *Not now*". Progress in
  words; a failed download says why and offers *Try again*.
- Failures with a next step: no microphone ("lumap found no microphone. Plug one in, or
  type instead."), too slow ("This computer is too slow to listen while a show plays.
  Using the smaller model."), did not understand ("I did not catch that" on the wall, and
  the typed box stays).
- Private tier: the button is greyed and says why and the smallest step out, as the card
  does today.
- In a show: holding to talk works if the owner allowed the companion in shows; nothing of
  the card is on the wall; Blackout is never blocked by listening.
- Privacy line, on the card and in the guide: "Sound is turned into words on this computer
  and then thrown away. No recording is kept."
- Docs: `docs/interactive/companion.md`, `docs/reference/troubleshooting.md`; CHANGELOG.
  A reviewer who did not write it reads every part: it is a microphone.

Split when taken: 1. the three faults in today's microphone path; 2. the speed and licence
study, ending in an ADR and a yes or no; 3. the `lumap-ears` helper and its bridge, with a
fake ear; 4. hold to talk on the card, key, controller and phone; 5. listening for its
name; 6. the optional download in the installer and the app.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-companion-real-ears.md -- document permission/privacy tier boundaries, external helper / secret handling, and local-only/SSRF invariants.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D9 (which models may ship, under which licences, and whether a helper program outside the no-unsafe rule may ship; all must be free to use and ship).

Note (2026-12-30, audit): This task covers the built-in offline ears only (100% local capture and transcription). Opt-in cloud STT and bidirectional realtime voice bridges (requiring explicit cloud consent and local VAD gating) are tracked separately in `companion-byo-stt-and-realtime-voice`.
