---
id: sound-odd-speakers-one-room
title: The TV, a Bluetooth speaker and the laptop together make surround
status: open
priority: 2
area: ambient
files: [crates/lumap-sources/src/audio/mixer.rs, crates/lumap-sources/src/audio/sink.rs, crates/lumap-sources/src/audio/player.rs]
depends: [sound-delay-that-measures-itself]
added: 2026-12-15
---

Why: hardly anybody has a 5.1 set. Nearly everybody has a television or sound bar in front and a small
speaker that can stand behind the sofa. Nothing common puts those together.

What: every output you tick on the Speakers card plays its own part of the room at the same time.

How:
- One sink per output. The mixer renders the room's layout once and deals each sink its channels.
  `SDL_AUDIO_DEVICE_NAME` already sends one ffplay to a named output (`player.rs`, `start_ffplay`); the
  mixer's own sink does not use it yet.
- Late speakers. Bluetooth is 30 to 250 ms late. Use the delay `sound-delay-that-measures-itself` keeps
  per output and hold the fast ones back to the slowest, up to 300 ms, for ambient sound only. Games and
  the companion do not wait: they use the fast outputs.
- Clocks drift: two outputs run apart by some ms a minute. `PcmSink::played` says where each is. Stretch
  each stream by at most 0.1 % to stay within 10 ms; a bigger gap is closed inside a quiet moment.
- The trick that makes cheap speakers sound good: rain, wind and fire need no sync at all. Each speaker
  gets its own independent rain (`sound-weather-all-round`), so lateness cannot be heard.
- A point sound between two outputs whose delay is not known uses only the nearer one: a doubled click
  is worse than a jump.
- Songs play on the front output only, unless every delay was measured.

Edge cases: an output vanishes while it plays (its share moves to the neighbours in half a second, no
click); Windows makes a new speaker the default (nothing moves: lumap names its outputs); the same
speaker listed twice (the knock shows it: *Same one as before*); a Bluetooth headset turning into its
telephone quality when a microphone opens (say so on the card).

Done when: tests with fake sinks that run 0.05 % fast and slow and 180 ms late stay within 10 ms over a
simulated hour; losing one moves its sounds; nothing starts a second player for the default output.
By ear, once, with the owner's speakers.
Size: large. Value: 5. Sure: 3.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## UI/UX

- Where: the Speakers card (`crates/lumap-app/src/editor/panels/speakers_card.rs`). Each output Windows lists is a row with a tick, its name, where it stands (front, behind, left, right: a choice, or dragged on the small picture of the room), its delay, and a *Knock* button that plays one short knock from that speaker only, so a person can tell which is which.
- Plain words for the states, on the row: "Playing the back of the room", "Late by 180 ms (Bluetooth): fine for rain and wind, not used for clicks", "Gone: its sounds moved to the front", "Same one as before" for a speaker listed twice, "This headset drops to telephone quality while its microphone is open".
- Nothing to set for sync: lumap holds the fast ones back by itself. An expert sees the numbers (delay, drift in ms a minute) in the row's details.
- Likely mistakes: a speaker ticked that is in another room: *Knock* makes that plain; unticking is instant. All unticked: sound goes to Windows' default output and the card says so.
- Songs: "Songs play from the front speaker. Measure every speaker's delay to play them all round." with the button from sound-delay-that-measures-itself.
- Accessible names on every row's tick, choice and *Knock* ("Knock on JBL Flip"); all by keyboard; states are words, not colour.
- Live show: a speaker vanishing moves its share with no click and puts a notice in the editor, nothing on the projector. *Knock* is off during a show. Quiet hours hold all of it as today.
- Phone remote: nothing.
- Guide: `docs/ambient/sound.md`. `docs/terms.json`. CHANGELOG under Added.

## Split when taken

Size is large by its own word. (1) One sink per ticked output, each playing its channels, with *Knock* and the vanish case. (2) Late speakers held to the slowest, and the rule that a point sound uses only the nearer output when a delay is unknown. (3) Drift: the 0.1 % stretch, tested over a simulated hour. Independent beds per speaker are sound-weather-all-round's work.

## Test that drives the real way in

The fake-sink tests in the task, plus a UI test that ticks two fake outputs on the Speakers card, presses *Knock* on one and finds only that sink played, then removes one and reads the row's "Gone" line.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/sound.md` -- spatial ambient sound routing and volume rules.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-sound-odd-speakers-one-room.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
